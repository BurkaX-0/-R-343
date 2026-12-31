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
  const read = () => (key in doc ? doc[key] : defaults[key]) as T;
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
    // Aynı alana art arda yazma (tuş vuruşları) tek adım sayılır
    if (last && last.key === key && now - last.at < 900 && !redoStack.length) {
      last.after = after;
      last.at = now;
    } else undoStack.push({ key, had: key in doc, before, after, at: now });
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
  const e = undoStack.pop();
  if (!e) return;
  redoStack.push(e);
  put(e.key, e.had, e.before);
  touch(true);
}
export function redo() {
  const e = redoStack.pop();
  if (!e) return;
  undoStack.push({ ...e, at: 0 });
  put(e.key, true, e.after);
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
export const fieldValue = <T,>(key: string, fallback: T): T => (key in doc ? doc[key] : key in defaults ? defaults[key] : fallback) as T;

export interface Recent {
  id: string;
  name: string;
  vehicle: Vehicle;
  at: number;
  doc: Doc;
}
export function recents(): Recent[] {
  try {
    const r = JSON.parse(localStorage.getItem(RECENT) ?? "[]");
    return Array.isArray(r) ? r.filter((p) => p && p.id && p.doc && ["fixed", "multirotor", "vtol"].includes(p.vehicle)) : [];
  } catch {
    return [];
  }
}
function remember() {
  if (!meta) return;
  const rest = recents().filter((r) => r.id !== meta!.id);
  let list: Recent[] = [{ id: meta.id, name: meta.name, vehicle: meta.vehicle, at: Date.now(), doc }, ...rest].slice(0, 8);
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

function start(d: Doc, m: { id?: string; name: string; vehicle: Vehicle }) {
  doc = d;
  undoStack = [];
  redoStack = [];
  meta = { id: m.id ?? `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 7)}`, name: m.name, vehicle: m.vehicle, dirty: false };
  subs.forEach((s) => s.forEach((f) => f()));
  pingMeta();
}
export const newProject = (vehicle: Vehicle, name: string) => start({}, { vehicle, name });
export const openRecent = (r: Recent) => start(r.doc, r);
export function closeProject() {
  clearTimeout(timer);
  if (undoStack.length || meta?.dirty) remember();
  meta = null;
  pingMeta();
}
export function renameProject(name: string) {
  if (!meta) return;
  meta = { ...meta, name };
  touch(true);
}

/** Proje dosyasını aç; tanınmazsa false. Tanınmayan alanlar taşınır, tür uymazsa alan atılır. */
export function openProjectText(text: string): boolean {
  try {
    const d = JSON.parse(text);
    if (d?.format !== "GR-343 project" || !(d.version >= 1) || typeof d.fields !== "object" || !d.fields || !["fixed", "multirotor", "vtol"].includes(d.vehicle)) return false;
    const fields: Doc = {};
    for (const [k, v] of Object.entries(d.fields)) {
      const def = defaults[k];
      if (def != null && v != null && (typeof def !== typeof v || Array.isArray(def) !== Array.isArray(v))) continue;
      fields[k] = v;
    }
    start(fields, { vehicle: d.vehicle, name: String(d.name ?? "") || "GR-343" });
    remember();
    return true;
  } catch {
    return false;
  }
}
export async function saveProject() {
  if (!meta) return;
  const text = JSON.stringify({ format: "GR-343 project", version: 1, name: meta.name, vehicle: meta.vehicle, fields: doc }, null, 1);
  const file = `${meta.name.replace(/[^\p{L}\p{N}._ -]/gu, "").trim() || "project"}.gr343`;
  if (await saveText(text, file, "application/json")) {
    touch(false);
  }
}

export function useProject() {
  const [, bump] = useState(0);
  useEffect(() => {
    const f = () => bump((n) => n + 1);
    metaSubs.add(f);
    return () => void metaSubs.delete(f);
  }, []);
  return { meta, canUndo: undoStack.length > 0, canRedo: redoStack.length > 0 };
}
