// Proje belgesi: bütün sekmelerin girdileri tek yerde. Kaydet/aç, geri al/
// yinele, son projeler ve otomatik kurtarma bu depo üzerinden çalışır.
import { useCallback, useEffect, useState } from "preact/hooks";
import { saveText } from "./files";

export type Vehicle = "fixed" | "multirotor" | "vtol";
type Doc = Record<string, unknown>;
interface Edit {
  key: string;
  had: boolean;
  before: unknown;
  after: unknown;
  at: number;
  /** Aynı kullanıcı eyleminde değişen alanlar tek adımda geri alınır */
  group: number;
}

let doc: Doc = {};
const defaults: Doc = {};
const subs = new Map<string, Set<() => void>>();
const metaSubs = new Set<() => void>();
const docSubs = new Set<() => void>();
let version = 0;
let undoStack: Edit[] = [];
let redoStack: Edit[] = [];
let meta: { id: string; name: string; vehicle: Vehicle; dirty: boolean } | null = null;
let timer: number | undefined;
let group = 0;
let groupOpen = false;
const currentGroup = () => {
  if (!groupOpen) {
    groupOpen = true;
    group++;
    queueMicrotask(() => (groupOpen = false));
  }
  return group;
};

// Dosyadan ya da eski kayıttan gelen değerler varsayılanın biçimine uydurulur:
// eksik alan varsayılandan tamamlanır, türü uymayan atılır. Arayüz böylece
// bozuk dosyayla çökmez.
const FAMILIES = ["electric", "slowfly", "apcsp", "apccf", "apc29ff", "ance", "grcp", "grcsp", "grsn", "gwsdd", "gwssf", "kavfk", "kyosho", "ma", "mae", "magf", "mas", "zin"];
const ENUMS: Record<string, string[]> = {
  "airfoil.source": ["naca", "lib", "file"],
  "airfoil.mode": ["inviscid", "viscous"],
  "flow.layer": ["speed", "pressure", "temperature"],
  "plane.view.color": ["dcp", "heat"],
  "wing.method": ["vlm", "vlm_visc", "llt"],
  "fwd.prop.family": FAMILIES,
  "lift.prop.family": FAMILIES,
  "bat.chemistry": ["lipo", "lihv", "liion"],
  "perf.aero.source": ["aircraft", "manual"],
  "plane.fuse.roundness": ["round", "soft", "box"],
  "mission.fixed.kind": ["idle", "climb", "cruise", "descent"],
  "mission.vtol.kind": ["idle", "vclimb", "hover", "transition", "climb", "cruise", "descent", "back", "vdescent"],
};
const isObj = (v: unknown): v is Doc => typeof v === "object" && v !== null && !Array.isArray(v);
function conform(v: unknown, def: unknown, path: string): unknown {
  if (v === undefined) return def;
  if (def === null) return v === null || typeof v === "string" ? v : null;
  if (Array.isArray(def)) {
    const list = Array.isArray(v) ? v.filter(isObj).slice(0, 100) : [];
    if (path === "wing.rows" ? list.length < 2 : !list.length) return def;
    return list.map((x) => conform(x, def[0], path));
  }
  if (isObj(def)) return isObj(v) ? Object.fromEntries(Object.entries(def).map(([k, d]) => [k, conform(v[k], d, `${path}.${k}`)])) : def;
  if (typeof def === "number") return (typeof v === "number" || (typeof v === "string" && v.trim() !== "")) && Number.isFinite(Number(v)) ? Number(v) : def;
  if (typeof def === "string") {
    const s = typeof v === "number" ? String(v) : v;
    return typeof s === "string" && (!ENUMS[path] || ENUMS[path].includes(s)) ? s : def;
  }
  return typeof v === typeof def ? v : def;
}
// Aynı değer aynı nesneye uyar: kancaların bağımlılık karşılaştırması bozulmasın
const cache = new Map<string, { raw: unknown; def: unknown; val: unknown }>();
function valueOf(key: string, def: unknown): unknown {
  if (!(key in doc)) return def;
  const raw = doc[key];
  const c = cache.get(key);
  if (c && c.raw === raw && c.def === def) return c.val;
  let val = conform(raw, def, key);
  if (same(val, raw)) val = raw;
  cache.set(key, { raw, def, val });
  return val;
}

const RECENT = "gr343.recent";
const same = (a: unknown, b: unknown) => a === b || JSON.stringify(a) === JSON.stringify(b);
const ping = (key: string) => {
  version++;
  subs.get(key)?.forEach((f) => f());
  docSubs.forEach((f) => f());
};
const pingMeta = () => metaSubs.forEach((f) => f());

function put(key: string, had: boolean, v: unknown) {
  if (had) doc = { ...doc, [key]: v };
  else {
    const { [key]: _, ...rest } = doc;
    doc = rest;
  }
  ping(key);
}

/** useState gibi, ama değer projeye yazılır. */
export function useField<T>(key: string, init: T): [T, (v: T | ((p: T) => T)) => void] {
  if (!(key in defaults)) defaults[key] = init;
  const read = () => valueOf(key, defaults[key]) as T;
  const [, bump] = useState(0);
  useEffect(() => {
    const f = () => bump((n) => n + 1);
    const s = subs.get(key) ?? new Set();
    subs.set(key, s.add(f));
    return () => void s.delete(f);
  }, [key]);
  const set = useCallback((v: T | ((p: T) => T)) => {
    const before = read();
    const after = typeof v === "function" ? (v as (p: T) => T)(before) : v;
    if (same(before, after)) return;
    const now = Date.now();
    const last = undoStack[undoStack.length - 1];
    const g = currentGroup();
    // Aynı alana art arda yazma (tuş vuruşları) tek adım sayılır
    if (last && last.key === key && now - last.at < 900 && !redoStack.length) {
      last.after = after;
      last.at = now;
      // Hemen geri alınan değişiklik (kutuyu işaretleyip kaldırma) boş adım bırakmasın
      if (same(last.before, after)) undoStack.pop();
    } else undoStack.push({ key, had: key in doc, before, after, at: now, group: g });
    if (undoStack.length > 300) undoStack.shift();
    redoStack = [];
    put(key, true, after);
    touch(true);
  }, [key]);
  return [read(), set];
}

function touch(dirty: boolean) {
  if (!meta) return;
  meta = { ...meta, dirty };
  pingMeta();
  clearTimeout(timer);
  timer = window.setTimeout(remember, 700);
}

export function undo() {
  const g = undoStack[undoStack.length - 1]?.group;
  if (g == null) return;
  while (undoStack.length && undoStack[undoStack.length - 1].group === g) {
    const e = undoStack.pop()!;
    redoStack.push(e);
    put(e.key, e.had, e.before);
  }
  touch(true);
}
export function redo() {
  const g = redoStack[redoStack.length - 1]?.group;
  if (g == null) return;
  while (redoStack.length && redoStack[redoStack.length - 1].group === g) {
    const e = redoStack.pop()!;
    undoStack.push({ ...e, at: 0 });
    put(e.key, true, e.after);
  }
  touch(true);
}

/** Herhangi bir alan değişince artan sayaç: başka sekmelerin girdilerini kullananlar için */
export function useDocVersion(): number {
  const [v, set] = useState(version);
  useEffect(() => {
    const f = () => set(version);
    f();
    docSubs.add(f);
    return () => void docSubs.delete(f);
  }, []);
  return v;
}

/** Birden çok alanı değiştiren işlemler (kanat/uçak dosyası açma) için okuma */
export const fieldValue = <T,>(key: string, fallback: T): T => {
  if (!(key in defaults)) defaults[key] = fallback;
  return valueOf(key, defaults[key]) as T;
};

// Yalnız görünümü ya da yardımcı araçları etkileyen alanlar
const COSMETIC = ["plane.view", "wing.wiz", "wing.wizTail", "lift.search", "airfoil.cadChord"];
/** Verilen öneklerle başlayan alanların imzası. Varsayılana elle geri yazılan alan, hiç yazılmamışla aynıdır. */
export const inputsOf = (prefixes: string[]) =>
  JSON.stringify(
    Object.keys(doc)
      .filter((k) => !COSMETIC.includes(k) && prefixes.some((p) => k.startsWith(p)) && !(k in defaults && same(doc[k], defaults[k])))
      .sort()
      .map((k) => [k, doc[k]]),
  );

export interface Recent {
  id: string;
  name: string;
  vehicle: Vehicle;
  at: number;
  doc: Doc;
  /** Dosyaya kaydedilmemiş değişiklik var */
  dirty?: boolean;
}
export function recents(): Recent[] {
  try {
    const r = JSON.parse(localStorage.getItem(RECENT) ?? "[]");
    return Array.isArray(r) ? r.filter((p) => p && typeof p.id === "string" && typeof p.name === "string" && isObj(p.doc) && ["fixed", "multirotor", "vtol"].includes(p.vehicle)) : [];
  } catch {
    return [];
  }
}
function remember() {
  timer = undefined;
  if (!meta) return;
  const rest = recents().filter((r) => r.id !== meta!.id);
  let list: Recent[] = [{ id: meta.id, name: meta.name, vehicle: meta.vehicle, at: Date.now(), doc, dirty: meta.dirty }, ...rest].slice(0, 8);
  // Kota dolarsa en eskileri bırak
  while (list.length) {
    try {
      localStorage.setItem(RECENT, JSON.stringify(list));
      return;
    } catch {
      list = list.slice(0, -1);
    }
  }
}
export function forget(id: string) {
  try {
    localStorage.setItem(RECENT, JSON.stringify(recents().filter((r) => r.id !== id)));
  } catch {
    /* depolama kapalı */
  }
}

function start(d: Doc, m: { id?: string; name: string; vehicle: Vehicle; dirty?: boolean }) {
  clearTimeout(timer);
  timer = undefined;
  doc = d;
  cache.clear();
  undoStack = [];
  redoStack = [];
  meta = { id: m.id ?? `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 7)}`, name: m.name, vehicle: m.vehicle, dirty: !!m.dirty };
  subs.forEach((s) => s.forEach((f) => f()));
  pingMeta();
}
export const newProject = (vehicle: Vehicle, name: string, d: Doc = {}) => start(d, { vehicle, name });
export const openRecent = (r: Recent) => start(r.doc, r);
export function closeProject() {
  clearTimeout(timer);
  timer = undefined;
  if (undoStack.length || meta?.dirty) remember();
  meta = null;
  pingMeta();
}
export function renameProject(name: string) {
  if (!meta) return;
  meta = { ...meta, name };
  touch(true);
}

/** Proje dosyasını aç; tanınmazsa false. Tanınmayan alanlar taşınır; değerler okunurken denetlenir. */
export function openProjectText(text: string): boolean {
  try {
    const d = JSON.parse(text);
    if (d?.format !== "GR-343 project" || !(d.version >= 1) || !isObj(d.fields) || !["fixed", "multirotor", "vtol"].includes(d.vehicle)) return false;
    const fields: Doc = {};
    for (const [k, v] of Object.entries(d.fields)) {
      if (k !== "__proto__") fields[k] = v;
    }
    const name = (typeof d.name === "string" && d.name.trim().slice(0, 120)) || "GR-343";
    // Aynı dosya yeniden açılınca listede ikinci kez görünmesin
    const twin = recents().find((r) => r.name === name && r.vehicle === d.vehicle && same(r.doc, fields));
    start(fields, { id: twin?.id, vehicle: d.vehicle, name });
    remember();
    return true;
  } catch {
    return false;
  }
}
export async function saveProject() {
  if (!meta) return;
  const saved = { id: meta.id, name: meta.name, doc };
  const text = JSON.stringify({ format: "GR-343 project", version: 1, name: meta.name, vehicle: meta.vehicle, fields: doc }, null, 1);
  const file = `${meta.name.replace(/[^\p{L}\p{N}.,_ -]/gu, "").trim() || "project"}.gr343`;
  if (await saveText(text, file, "application/json") && meta?.id === saved.id) {
    // Kaydetme penceresi açıkken yapılan değişiklik kaydedilmiş sayılmaz
    touch(meta.name !== saved.name || doc !== saved.doc);
  }
}
// Pencere, bekleyen kayıt yazılmadan kapanabilir
const flush = () => {
  if (!meta || timer === undefined) return;
  clearTimeout(timer);
  remember();
};
window.addEventListener("pagehide", flush);
window.addEventListener("blur", flush);

export function useProject() {
  const [, bump] = useState(0);
  useEffect(() => {
    const f = () => bump((n) => n + 1);
    metaSubs.add(f);
    return () => void metaSubs.delete(f);
  }, []);
  return { meta, canUndo: undoStack.length > 0, canRedo: redoStack.length > 0 };
}
