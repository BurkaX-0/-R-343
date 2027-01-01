//! Profil dışa aktarma: DXF (AutoCAD 2000) ve SolidWorks "XYZ noktalarından
//! eğri" metni. Üst ve alt yüzey birer kübik B-spline; ikisi de konturun tek
//! C² spline'ının parçaları olduğundan hücum kenarında teğet süreklidir.

use super::spline::Spline;
use super::Airfoil;
use std::fmt::Write;

struct Curve {
    knots: Vec<f64>,
    ctrl: Vec<(f64, f64)>,
}

/// Konturun spline'ı üzerinde [a, b] parçasını, düğümleri `ks` olan C²
/// B-spline'a tam çevirir (denetim noktaları: polar biçim / blossom).
fn bspline(sx: &Spline, sy: &Spline, ks: &[f64]) -> Curve {
    let n = ks.len() - 1;
    let mut kn = vec![ks[0]; 3];
    kn.extend_from_slice(ks);
    kn.extend([ks[n]; 3]);
    let blossom = |f: &Spline, seg: usize, t: [f64; 3]| {
        let (a, b) = (ks[seg], ks[seg + 1]);
        let h = b - a;
        let ((y0, d0), (y1, d1)) = (f.eval(a + 1e-12 * h), f.eval(b - 1e-12 * h));
        let (c0, c1) = (y0, d0);
        let c2 = (3.0 * (y1 - y0) / h - 2.0 * d0 - d1) / h;
        let c3 = (d0 + d1 - 2.0 * (y1 - y0) / h) / (h * h);
        let [u, v, w] = t.map(|q| q - a);
        c0 + c1 * (u + v + w) / 3.0 + c2 * (u * v + v * w + u * w) / 3.0 + c3 * u * v * w
    };
    let ctrl = (0..n + 3)
        .map(|i| {
            let t = [kn[i + 1], kn[i + 2], kn[i + 3]];
            // t üçlüsünü kapsayan bir parça: orta düğümün hemen solundaki
            let seg = (i as isize - 1).clamp(0, n as isize - 1) as usize;
            (blossom(sx, seg, t), blossom(sy, seg, t))
        })
        .collect();
    Curve { knots: kn, ctrl }
}

/// (üst: firar → hücum, alt: hücum → firar)
fn curves(foil: &Airfoil) -> (Curve, Curve) {
    let src = foil.normalized();
    // Az denetim noktası SolidWorks'te düzenlemeyi kolaylaştırır; ama flap
    // köşesi, sivri kuyruk gibi yerler daha sık düğüm ister (100 düğümde 20°
    // flap köşesi 2 mm/m kayıyordu). Sapma 1e-4 veteri aşarsa sıklaştır, en
    // sonunda özgün noktaların kendisini kullan.
    let fit = |f: &Airfoil| {
        let s = f.arc_length();
        let (sx, sy) = (Spline::new(&s, &f.x), Spline::new(&s, &f.y));
        (s, sx, sy)
    };
    let (f, (s, sx, sy)) = [100, 160, 240]
        .iter()
        .map(|&n| {
            let f = src.repanel(n);
            let c = fit(&f);
            (f, c)
        })
        .find(|(_, (s, sx, sy))| deviation(&src, s, sx, sy) < 1e-4)
        .unwrap_or_else(|| {
            let c = fit(&src);
            (src.clone(), c)
        });
    // Hücum kenarı: dx/ds = 0
    let i = (1..f.len() - 1).min_by(|&a, &b| f.x[a].total_cmp(&f.x[b])).unwrap();
    let (mut a, mut b) = (s[i - 1], s[i + 1]);
    for _ in 0..60 {
        let c = 0.5 * (a + b);
        if sx.eval(c).1 < 0.0 { a = c } else { b = c }
    }
    let le = 0.5 * (a + b);
    // LE'ye çok yakın düğüm varsa onun yerine LE kullanılır. Parça spline'ın
    // gerçek kırılma noktalarını kapsamalı; atılan düğüm yalnız birkaç µ'lük.
    let near = 1e-6;
    let mut up: Vec<f64> = s.iter().copied().filter(|q| *q < le - near).collect();
    up.push(le);
    let mut lo = vec![le];
    lo.extend(s.iter().copied().filter(|q| *q > le + near));
    let (u, mut l) = (bspline(&sx, &sy, &up), bspline(&sx, &sy, &lo));
    // İki eğri hücum kenarında tam aynı noktada buluşur (CAD'de kapalı kontur)
    l.ctrl[0] = u.ctrl[u.ctrl.len() - 1];
    (u, l)
}

/// Özgün noktaların spline eğrisine en büyük uzaklığı
fn deviation(src: &Airfoil, s: &[f64], sx: &Spline, sy: &Spline) -> f64 {
    let mut q: Vec<(f64, f64)> = vec![];
    for w in s.windows(2) {
        for k in 0..4 {
            let t = w[0] + (w[1] - w[0]) * k as f64 / 4.0;
            q.push((sx.eval(t).0, sy.eval(t).0));
        }
    }
    q.push((sx.eval(s[s.len() - 1]).0, sy.eval(s[s.len() - 1]).0));
    src.x
        .iter()
        .zip(&src.y)
        .map(|(&x, &y)| {
            q.windows(2)
                .map(|w| {
                    let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
                    let t = (((x - w[0].0) * dx + (y - w[0].1) * dy) / (dx * dx + dy * dy).max(1e-300)).clamp(0.0, 1.0);
                    (x - w[0].0 - t * dx).hypot(y - w[0].1 - t * dy)
                })
                .fold(f64::INFINITY, f64::min)
        })
        .fold(0.0, f64::max)
}

pub fn dxf(foil: &Airfoil, chord: f64, polyline: bool) -> String {
    let (up, lo) = curves(foil);
    let mut o = String::new();
    let mut h = 0x30;
    let mut next = || {
        h += 1;
        h
    };
    let mut g = |c: i32, v: &str| {
        let _ = write!(o, "{c}\r\n{v}\r\n");
    };
    let f = |v: f64| format!("{:.9}", v * chord);
    for (c, v) in [(0, "SECTION"), (2, "HEADER"), (9, "$ACADVER"), (1, "AC1015"), (9, "$INSUNITS"), (70, "4"), (9, "$MEASUREMENT"), (70, "1"), (9, "$HANDSEED"), (5, "FFFF"), (0, "ENDSEC"), (0, "SECTION"), (2, "CLASSES"), (0, "ENDSEC"), (0, "SECTION"), (2, "TABLES")] {
        g(c, v);
    }
    let table = |g: &mut dyn FnMut(i32, &str), name: &str, handle: &str, n: usize| {
        for (c, v) in [(0, "TABLE"), (2, name), (5, handle), (330, "0"), (100, "AcDbSymbolTable"), (70, &n.to_string())] {
            g(c, v);
        }
    };
    table(&mut g, "VPORT", "8", 0);
    g(0, "ENDTAB");
    table(&mut g, "LTYPE", "5", 4);
    for (hd, name, desc, pat) in [("14", "ByBlock", "", &[][..]), ("15", "ByLayer", "", &[][..]), ("16", "Continuous", "Solid line", &[][..]), ("17", "DASHED", "Dashed __ __ __", &[12.7, -6.35][..])] {
        let flen = pat.iter().map(|v: &f64| v.abs()).sum::<f64>().to_string();
        for (c, v) in [(0, "LTYPE"), (5, hd), (330, "5"), (100, "AcDbSymbolTableRecord"), (100, "AcDbLinetypeTableRecord"), (2, name), (70, "0"), (3, desc), (72, "65"), (73, &pat.len().to_string()), (40, &flen)] {
            g(c, v);
        }
        for p in pat {
            g(49, &p.to_string());
            g(74, "0");
        }
    }
    g(0, "ENDTAB");
    table(&mut g, "LAYER", "2", 3);
    for (hd, name, lt, col) in [("10", "0", "Continuous", "7"), ("18", "PROFIL", "Continuous", "7"), ("19", "VETER", "DASHED", "8")] {
        for (c, v) in [(0, "LAYER"), (5, hd), (330, "2"), (100, "AcDbSymbolTableRecord"), (100, "AcDbLayerTableRecord"), (2, name), (70, "0"), (62, col), (6, lt), (370, "-3"), (390, "F")] {
            g(c, v);
        }
    }
    g(0, "ENDTAB");
    table(&mut g, "STYLE", "3", 1);
    for (c, v) in [(0, "STYLE"), (5, "11"), (330, "3"), (100, "AcDbSymbolTableRecord"), (100, "AcDbTextStyleTableRecord"), (2, "Standard"), (70, "0"), (40, "0"), (41, "1"), (50, "0"), (71, "0"), (42, "2.5"), (3, "txt"), (4, "")] {
        g(c, v);
    }
    g(0, "ENDTAB");
    for (n, hd) in [("VIEW", "6"), ("UCS", "7")] {
        table(&mut g, n, hd, 0);
        g(0, "ENDTAB");
    }
    table(&mut g, "APPID", "9", 1);
    for (c, v) in [(0, "APPID"), (5, "12"), (330, "9"), (100, "AcDbSymbolTableRecord"), (100, "AcDbRegAppTableRecord"), (2, "ACAD"), (70, "0"), (0, "ENDTAB")] {
        g(c, v);
    }
    table(&mut g, "DIMSTYLE", "A", 0);
    g(100, "AcDbDimStyleTable");
    g(0, "ENDTAB");
    table(&mut g, "BLOCK_RECORD", "1", 2);
    for (hd, n) in [("1F", "*Model_Space"), ("1B", "*Paper_Space")] {
        for (c, v) in [(0, "BLOCK_RECORD"), (5, hd), (330, "1"), (100, "AcDbSymbolTableRecord"), (100, "AcDbBlockTableRecord"), (2, n)] {
            g(c, v);
        }
    }
    for (c, v) in [(0, "ENDTAB"), (0, "ENDSEC"), (0, "SECTION"), (2, "BLOCKS")] {
        g(c, v);
    }
    for (b, e, own, n) in [("20", "21", "1F", "*Model_Space"), ("1C", "1D", "1B", "*Paper_Space")] {
        for (c, v) in [(0, "BLOCK"), (5, b), (330, own), (100, "AcDbEntity"), (8, "0"), (100, "AcDbBlockBegin"), (2, n), (70, "0"), (10, "0"), (20, "0"), (30, "0"), (3, n), (1, ""), (0, "ENDBLK"), (5, e), (330, own), (100, "AcDbEntity"), (8, "0"), (100, "AcDbBlockEnd")] {
            g(c, v);
        }
    }
    for (c, v) in [(0, "ENDSEC"), (0, "SECTION"), (2, "ENTITIES")] {
        g(c, v);
    }
    let mut head = |g: &mut dyn FnMut(i32, &str), kind: &str, layer: &str| {
        for (c, v) in [(0, kind), (5, &format!("{:X}", next())[..]), (330, "1F"), (100, "AcDbEntity"), (8, layer)] {
            g(c, v);
        }
    };
    if polyline {
        let p = foil.normalized();
        head(&mut g, "LWPOLYLINE", "PROFIL");
        for (c, v) in [(100, "AcDbPolyline"), (90, &p.len().to_string()[..]), (70, "1")] {
            g(c, v);
        }
        for (x, y) in p.x.iter().zip(&p.y) {
            g(10, &f(*x));
            g(20, &f(*y));
        }
    } else {
        for c in [&up, &lo] {
            head(&mut g, "SPLINE", "PROFIL");
            let (nk, nc) = (c.knots.len().to_string(), c.ctrl.len().to_string());
            for (k, v) in [(100, "AcDbSpline"), (210, "0"), (220, "0"), (230, "1"), (70, "8"), (71, "3"), (72, &nk), (73, &nc), (74, "0"), (42, "0.0000001"), (43, "0.0000001")] {
                g(k, v);
            }
            for k in &c.knots {
                g(40, &format!("{k:.12}"));
            }
            for (x, y) in &c.ctrl {
                g(10, &f(*x));
                g(20, &f(*y));
                g(30, "0");
            }
        }
    }
    let line = |g: &mut dyn FnMut(i32, &str), a: (f64, f64), b: (f64, f64)| {
        for (k, v) in [(100, "AcDbLine"), (10, &f(a.0)[..]), (20, &f(a.1)), (30, "0"), (11, &f(b.0)), (21, &f(b.1)), (31, "0")] {
            g(k, v);
        }
    };
    let (t0, t1) = (up.ctrl[0], *lo.ctrl.last().unwrap());
    if !polyline && (t0.0 - t1.0).hypot(t0.1 - t1.1) > 1e-7 {
        head(&mut g, "LINE", "PROFIL");
        line(&mut g, t1, t0);
    }
    head(&mut g, "LINE", "VETER");
    line(&mut g, lo.ctrl[0], (0.5 * (t0.0 + t1.0), 0.5 * (t0.1 + t1.1)));
    for (c, v) in [(0, "ENDSEC"), (0, "SECTION"), (2, "OBJECTS"), (0, "DICTIONARY"), (5, "C"), (330, "0"), (100, "AcDbDictionary"), (281, "1"), (3, "ACAD_GROUP"), (350, "D"), (0, "DICTIONARY"), (5, "D"), (330, "C"), (100, "AcDbDictionary"), (281, "1"), (0, "ENDSEC"), (0, "EOF")] {
        g(c, v);
    }
    o
}

/// x y z (mm), başlıksız; konturu firar kenarından tek geçişte dolaşır
pub fn xyz(foil: &Airfoil, chord: f64) -> String {
    let p = foil.normalized();
    p.x.iter().zip(&p.y).map(|(x, y)| format!("{:.6} {:.6} 0.000000\r\n", x * chord, y * chord)).collect()
}

#[cfg(test)]
mod tests {
    use super::super::naca::naca;
    use super::*;

    fn eval(c: &Curve, t: f64) -> (f64, f64) {
        // de Boor
        let k = (3..c.ctrl.len()).rev().find(|&i| c.knots[i] <= t).unwrap_or(3);
        let mut d: Vec<(f64, f64)> = (0..4).map(|j| c.ctrl[j + k - 3]).collect();
        for r in 1..4 {
            for j in (r..4).rev() {
                let i = j + k - 3;
                let a = (t - c.knots[i]) / (c.knots[i + 4 - r] - c.knots[i]);
                d[j] = ((1.0 - a) * d[j - 1].0 + a * d[j].0, (1.0 - a) * d[j - 1].1 + a * d[j].1);
            }
        }
        d[3]
    }

    /// Flap köşesi, kubbeli kamber ve sivri kuyruk: özgün noktalar eğriden en
    /// çok 0,1 mm/m sapar; iki parça hücum kenarında tam birleşir
    #[test]
    fn spline_follows_corners() {
        let flap = super::super::edit::flap(&naca("2412", 200, false).unwrap(), 0.75, 0.5, 20.0).unwrap();
        for f in [flap.clone(), flap.repanel(160), naca("9225", 200, true).unwrap(), naca("0004", 200, true).unwrap(), super::super::db::get("s1223").unwrap().airfoil()] {
            let (u, l) = curves(&f);
            assert_eq!(*u.ctrl.last().unwrap(), l.ctrl[0]);
            let n = f.normalized();
            let q: Vec<(f64, f64)> = [&u, &l].iter().flat_map(|c| (0..=3000).map(|i| eval(c, (c.knots[0] + (c.knots.last().unwrap() - c.knots[0]) * i as f64 / 3000.0).min(c.knots.last().unwrap() - 1e-12))).collect::<Vec<_>>()).collect();
            let d = n.x.iter().zip(&n.y).map(|(x, y)| q.windows(2).map(|w| {
                let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
                let t = (((x - w[0].0) * dx + (y - w[0].1) * dy) / (dx * dx + dy * dy).max(1e-300)).clamp(0.0, 1.0);
                (x - w[0].0 - t * dx).hypot(y - w[0].1 - t * dy)
            }).fold(1.0, f64::min)).fold(0.0, f64::max);
            assert!(d < 1.2e-4, "{} {d}", f.name);
        }
    }

    #[test]
    fn spline_reproduces_naca() {
        let f = naca("2412", 200, false).unwrap();
        let (u, l) = curves(&f);
        assert!(u.ctrl.len() <= 70 && l.ctrl.len() <= 70, "{} {}", u.ctrl.len(), l.ctrl.len());
        let n = f.normalized();
        for c in [&u, &l] {
            assert_eq!(c.knots.len(), c.ctrl.len() + 4);
            for i in 1..300 {
                let t = c.knots[0] + (c.knots.last().unwrap() - c.knots[0]) * i as f64 / 300.0;
                let (x, y) = eval(c, t);
                // Kontur çokgenine uzaklık
                let d = (0..n.len() - 1).map(|k| {
                    let (ax, ay, bx, by) = (n.x[k], n.y[k], n.x[k + 1], n.y[k + 1]);
                    let q = (((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / ((bx - ax).powi(2) + (by - ay).powi(2))).clamp(0.0, 1.0);
                    (x - ax - q * (bx - ax)).hypot(y - ay - q * (by - ay))
                }).fold(1.0, f64::min);
                assert!(d < 1e-4, "{t} {d}");
            }
        }
        // Ortak hücum kenarı, düşey teğet
        let (a, b) = (*u.ctrl.last().unwrap(), l.ctrl[0]);
        assert!((a.0 - b.0).hypot(a.1 - b.1) < 1e-9);
        assert!((l.ctrl[1].0 - l.ctrl[0].0).abs() < 1e-6);
    }
}
