"""UIUC Propeller Database arşivini prop_fit örneğinin girdisine çevirir.

python tools/uiuc_props.py <props klasörü> > /tmp/uiuc/all.txt
cargo run --release -p gr-core --example prop_fit -- fit final > final.txt
python tools/blades.py final.txt > crates/gr-core/src/propulsion/blades.rs
"""
import collections, os, re, sys

root = sys.argv[1]
props = collections.OrderedDict()
for vol in ("volume-1", "volume-2"):
    d = os.path.join(root, vol, "data")
    for f in sorted(os.listdir(d)):
        m = re.match(r"([a-z0-9]+)_([\d.]+)x([\d.]+)(?:_(.*))?\.txt$", f)
        # da4022/da4052 iki palalı değil; çapı mm olanlar atlanır
        if not m or float(m[2]) > 25 or m[1] in ("da4022", "da4052") or "spec" in (m[4] or ""):
            continue
        rows = []
        for line in open(os.path.join(d, f), errors="ignore"):
            try:
                v = [float(x) for x in line.split()]
            except ValueError:
                continue
            if len(v) >= 3:
                rows.append(v[:3])
        e = props.setdefault(f"{m[1]}_{m[2]}x{m[3]}", {"b": m[1], "d": m[2], "p": m[3], "g": [], "s": [], "j": []})
        rest = m[4] or ""
        rpm = re.search(r"_(\d{3,5})$", rest)
        if rest == "geom":
            e["g"] = rows
        elif "static" in rest:
            e["s"] += [r for r in rows if r[1] > 0]
        elif rpm:
            e["j"].append((float(rpm[1]), [r for r in rows if r[1] > 0.008 and r[2] > 0]))
thin = lambda v, n: v[:: max(1, len(v) // n)]
for name, e in props.items():
    if not e["s"] and not e["j"]:
        continue
    print("P", name, e["b"], e["d"], e["p"])
    for r in e["g"]:
        print("G", *r)
    for r in thin(e["s"], 6):
        print("S", *r)
    sw = sorted(e["j"])
    for rpm, rows in sw if len(sw) <= 2 else [sw[0], sw[-1]]:
        for r in thin(rows, 8):
            print("J", rpm, *r)
