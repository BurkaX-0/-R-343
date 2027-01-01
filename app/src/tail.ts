// Kuyruk ve gövdenin varsayılanları ve kanatla birlikte ölçeklenmesi.
import { parseNum } from "./unitsys";

export interface Tail {
  on: boolean;
  span: string;
  root: string;
  tip: string;
  sweep: string;
  x: string;
  z: string;
  incidence: string;
  dihedral: string;
  airfoil: string;
}
export const DEFAULT_HT: Tail = { on: true, span: "0.60", root: "0.16", tip: "0.11", sweep: "0.03", x: "0.95", z: "0.05", incidence: "-1", dihedral: "0", airfoil: "0009" };
export const DEFAULT_VT: Tail = { on: true, span: "0.22", root: "0.18", tip: "0.10", sweep: "0.08", x: "0.93", z: "0.05", incidence: "0", dihedral: "0", airfoil: "0009" };
export const DEFAULT_FUSE = { on: true, length: "1.1", width: "0.10", height: "0.12", roundness: "round" };

type Section = { y: string; chord: string };
/** Kanat alanı ve açıklığı; okunamıyorsa null */
function size(rows: Section[]) {
  const p = rows.map((r) => [parseNum(r.y), parseNum(r.chord)]);
  let s = 0;
  for (let i = 1; i < p.length; i++) s += (p[i][0] - p[i - 1][0]) * (p[i][1] + p[i - 1][1]);
  const b = 2 * (p[p.length - 1]?.[0] ?? NaN);
  return s > 0 && b > 0 && Number.isFinite(s * b) ? { s, b } : null;
}

/** Boylar açıklıkla; kuyruk alanları, kuyruk hacim oranları (V_H, V_V) aynı kalacak biçimde değişir. */
export function scaleTail(from: Section[], to: Section[], ht: Tail, vt: Tail, fuse: typeof DEFAULT_FUSE) {
  const [a, z] = [size(from), size(to)];
  if (!a || !z) return null;
  const k = z.b / a.b;
  const mul = (v: string, f: number) => {
    const x = parseNum(v);
    return Number.isFinite(x) ? String(+(x * f).toFixed(4)) : v;
  };
  const tail = (t: Tail, f: number): Tail => ({ ...t, span: mul(t.span, f), root: mul(t.root, f), tip: mul(t.tip, f), sweep: mul(t.sweep, f), x: mul(t.x, k), z: mul(t.z, k) });
  return {
    ht: tail(ht, Math.sqrt((z.s * z.s) / z.b / ((a.s * a.s) / a.b) / k)),
    vt: tail(vt, Math.sqrt(z.s / a.s)),
    fuse: { ...fuse, length: mul(fuse.length, k), width: mul(fuse.width, k), height: mul(fuse.height, k) },
  };
}
