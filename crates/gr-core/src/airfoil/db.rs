//! Gömülü profil kütüphanesi (UIUC Airfoil Coordinates Database, M. Selig).
//!
//! Biçim (deflate öncesi): "GRDB1", girdi sayısı, her girdi için
//! kimlik, başlık, kesit özellikleri ve 1e-6 ile nicelenmiş koordinatların
//! zigzag-varint farkları. Kayıp yalnızca 1e-6 birimlik yuvarlamadır.

use super::Airfoil;
use std::sync::OnceLock;

const MAGIC: &[u8] = b"GRDB1";
const Q: f64 = 1e6;

#[derive(Debug, Clone)]
pub struct Entry {
    pub id: String,
    pub title: String,
    /// Normalize edilmiş profilde en büyük kalınlık / veter ve konumu.
    pub thickness: f64,
    pub thickness_x: f64,
    pub camber: f64,
    pub camber_x: f64,
    x: Vec<f64>,
    y: Vec<f64>,
}

impl Entry {
    pub fn airfoil(&self) -> Airfoil {
        let name = if self.title.is_empty() { self.id.clone() } else { self.title.clone() };
        Airfoil::new(name, self.x.clone(), self.y.clone()).expect("veritabanı girdisi doğrulanmıştı")
    }
}

fn put_var(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn put_i(out: &mut Vec<u8>, v: i64) {
    put_var(out, ((v << 1) ^ (v >> 63)) as u64);
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    put_var(out, s.len() as u64);
    out.extend_from_slice(s.as_bytes());
}

struct Rd<'a>(&'a [u8], usize);

impl Rd<'_> {
    fn var(&mut self) -> Option<u64> {
        let mut v = 0u64;
        for sh in (0..64).step_by(7) {
            let b = *self.0.get(self.1)?;
            self.1 += 1;
            v |= u64::from(b & 0x7f) << sh;
            if b < 0x80 {
                return Some(v);
            }
        }
        None
    }
    fn int(&mut self) -> Option<i64> {
        let u = self.var()?;
        Some((u >> 1) as i64 ^ -((u & 1) as i64))
    }
    fn string(&mut self) -> Option<String> {
        let n = self.var()? as usize;
        let s = self.0.get(self.1..self.1 + n)?;
        self.1 += n;
        String::from_utf8(s.to_vec()).ok()
    }
}

/// Girdileri kodlar ve sıkıştırır (derleme aracı ve testler kullanır).
pub fn encode(items: &[(String, String, Airfoil)]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    put_var(&mut out, items.len() as u64);
    for (id, title, a) in items {
        put_str(&mut out, id);
        put_str(&mut out, title);
        let sp = a.normalized().section_props();
        for v in [sp.max_thickness, sp.max_thickness_x, sp.max_camber, sp.max_camber_x] {
            put_i(&mut out, (v * 1e4).round() as i64);
        }
        put_var(&mut out, a.x.len() as u64);
        for c in [&a.x, &a.y] {
            let mut prev = 0i64;
            for &v in c.iter() {
                let q = (v * Q).round() as i64;
                put_i(&mut out, q - prev);
                prev = q;
            }
        }
    }
    miniz_oxide::deflate::compress_to_vec(&out, 10)
}

pub fn decode(blob: &[u8]) -> Option<Vec<Entry>> {
    let raw = miniz_oxide::inflate::decompress_to_vec(blob).ok()?;
    if !raw.starts_with(MAGIC) {
        return None;
    }
    let mut r = Rd(&raw, MAGIC.len());
    let n = r.var()? as usize;
    let mut v = Vec::with_capacity(n);
    for _ in 0..n {
        let id = r.string()?;
        let title = r.string()?;
        let mut p = [0.0; 4];
        for x in &mut p {
            *x = r.int()? as f64 / 1e4;
        }
        let np = r.var()? as usize;
        let mut c = [Vec::with_capacity(np), Vec::with_capacity(np)];
        for col in &mut c {
            let mut acc = 0i64;
            for _ in 0..np {
                acc += r.int()?;
                col.push(acc as f64 / Q);
            }
        }
        let [x, y] = c;
        v.push(Entry { id, title, thickness: p[0], thickness_x: p[1], camber: p[2], camber_x: p[3], x, y });
    }
    Some(v)
}

static BLOB: &[u8] = include_bytes!("../../data/uiuc.grdb");

/// Tüm kütüphane (ilk çağrıda bir kez açılır).
pub fn all() -> &'static [Entry] {
    static DB: OnceLock<Vec<Entry>> = OnceLock::new();
    DB.get_or_init(|| decode(BLOB).unwrap_or_default())
}

pub fn get(id: &str) -> Option<&'static Entry> {
    let find = |id: &str| all().iter().find(|e| e.id.eq_ignore_ascii_case(id));
    // "Clark Y" → "clarky": kimliklerde boşluk yoktur
    find(id).or_else(|| find(&id.split_whitespace().collect::<String>()))
}

/// Ad/başlıkta geçen kelimelerin hepsini içeren girdiler (büyük/küçük harf
/// ve boşluk/tire farkı gözetmez). Tam kimlik eşleşmesi öne alınır.
pub fn search(query: &str) -> Vec<&'static Entry> {
    let norm = |s: &str| s.to_lowercase().replace(['-', '_', ' '], "");
    let words: Vec<String> = query.split_whitespace().map(norm).filter(|w| !w.is_empty()).collect();
    let mut hits: Vec<(u8, &Entry)> = all()
        .iter()
        .filter_map(|e| {
            let hay = format!("{}{}", norm(&e.id), norm(&e.title));
            if !words.iter().all(|w| hay.contains(w.as_str())) {
                return None;
            }
            let id = norm(&e.id);
            let q = words.concat();
            let rank = if id == q { 0 } else if id.starts_with(&q) { 1 } else { 2 };
            Some((rank, e))
        })
        .collect();
    hits.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.id.cmp(&b.1.id)));
    hits.into_iter().map(|h| h.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_loads_and_is_complete() {
        let db = all();
        assert!(db.len() > 2100, "kütüphane boyutu {}", db.len());
        for e in db {
            let a = e.airfoil();
            assert!(a.len() >= 10, "{}", e.id);
            assert!(e.thickness > 0.0 && e.thickness < 0.9, "{} t={}", e.id, e.thickness);
        }
    }

    #[test]
    fn known_entries_match_reference_geometry() {
        // NACA 2412: t = %12 (x≈0,30), kambur %2 (x=0,40)
        let e = get("naca2412").expect("naca2412");
        assert!((e.thickness - 0.12).abs() < 0.002, "t={}", e.thickness);
        assert!((e.camber - 0.02).abs() < 0.001, "m={}", e.camber);
        assert!((e.camber_x - 0.40).abs() < 0.03, "p={}", e.camber_x);
        // Eppler 387: %9,06 kalınlık (Selig'in E387 verisi)
        let e = get("e387").expect("e387");
        assert!((e.thickness - 0.0906).abs() < 0.001, "t={}", e.thickness);
        assert_eq!(search("clark y").first().map(|e| e.id.as_str()), Some("clarky"));
    }

    #[test]
    fn roundtrip_precision() {
        let a = crate::airfoil::naca::naca("4415", 80, false).unwrap();
        let blob = encode(&[("t".into(), "T".into(), a.clone())]);
        let d = decode(&blob).unwrap();
        let b = d[0].airfoil();
        for i in 0..a.len() {
            assert!((a.x[i] - b.x[i]).abs() <= 0.6e-6 && (a.y[i] - b.y[i]).abs() <= 0.6e-6);
        }
    }
}
