// Sol menüdeki kısa sonuçlar. Her sayfa son sonucunu buraya yazar; girdileri
// sonradan değişen sayfanın sonucu "eski" sayılır (gizli sayfa çözülmez).
import { useEffect, useState } from "preact/hooks";
import { HelpKey } from "./help";
import { inputsOf } from "./project";

const PLANE = ["wing.rows", "plane."];
const POWER = ["fwd.", "bat", "env"];
const LIFT = ["lift.", "copter.mass", "plane.massText", "bat", "env"];
/** Sayfanın sonucunu belirleyen alanlar (önek) */
const INPUTS: Record<HelpKey, string[]> = {
  airfoil: ["airfoil."],
  navWing: ["wing."],
  navPlane: PLANE,
  navPropulsion: POWER,
  navPerformance: ["perf.", ...PLANE, ...POWER],
  navMission: ["mission.", "perf.aero", ...PLANE, ...POWER, ...LIFT],
  navMultirotor: LIFT,
  navLift: LIFT,
};

interface Entry {
  text: string;
  bad: boolean;
  inputs: string;
}
const store = new Map<HelpKey, Entry>();
const subs = new Set<() => void>();
const ping = () => subs.forEach((f) => f());

export const clearSummaries = () => {
  store.clear();
  ping();
};
export const isOld = (k: HelpKey) => store.has(k) && store.get(k)!.inputs !== inputsOf(INPUTS[k]);

export function useSummaries() {
  const [, bump] = useState(0);
  useEffect(() => {
    const f = () => bump((n) => n + 1);
    subs.add(f);
    return () => void subs.delete(f);
  }, []);
  return store;
}

/** `ready`: ekrandaki sonuç güncel girdilere ait. Kısa bekleme, girdi değişince
 *  başlayacak yeni hesabın önüne geçilmesini önler. */
export function useSummary(key: HelpKey, active: boolean, ready: boolean, text: string, bad: boolean, version: number) {
  useEffect(() => {
    if (!active || !ready) return;
    const timer = setTimeout(() => {
      store.set(key, { text, bad, inputs: inputsOf(INPUTS[key]) });
      ping();
    }, 450);
    return () => clearTimeout(timer);
  }, [key, active, ready, text, bad, version]);
}
