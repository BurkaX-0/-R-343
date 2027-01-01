// Görünüm: açık, koyu ya da sisteme uyan. Baskı her zaman açık palettir (styles.css).
import { useState } from "preact/hooks";

export type Theme = "light" | "dark" | "system";
const KEY = "gr343.theme";
const sys = window.matchMedia("(prefers-color-scheme: dark)");

function load(): Theme {
  try {
    const v = localStorage.getItem(KEY);
    return v === "dark" || v === "system" ? v : "light";
  } catch {
    return "light";
  }
}

let current = load();

function apply() {
  const dark = current === "dark" || (current === "system" && sys.matches);
  document.documentElement.dataset.theme = dark ? "dark" : "light";
  // Pencere başlığı da aynı tonda olsun (tarayıcıda Tauri yok)
  const tauri = (window as unknown as { __TAURI_INTERNALS__?: { invoke: (c: string, a: object) => Promise<unknown> } }).__TAURI_INTERNALS__;
  tauri?.invoke("set_theme", { theme: current }).catch(() => {});
}
sys.addEventListener("change", apply);
apply();

export function useTheme(): [Theme, (t: Theme) => void] {
  const [v, set] = useState(current);
  return [
    v,
    (t) => {
      current = t;
      try {
        localStorage.setItem(KEY, t);
      } catch {
        /* yalnız bu oturumda geçerli olur */
      }
      apply();
      set(t);
    },
  ];
}

/** Projede saklanan seri renkleri koyu zeminde okunan karşılıklarıyla çizilir. */
const SERIES = ["#2a5c8a", "#d4461a", "#3d7a4a", "#7a5899", "#8a6a1c", "#1e2833"];
export const POLAR_COLORS = SERIES;
export const seriesColor = (c: string) => {
  const i = SERIES.indexOf(c);
  return i < 0 ? c : `var(--s${i + 1})`;
};
