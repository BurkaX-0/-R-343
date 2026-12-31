// Birim sistemi: proje her zaman SI saklar; ABD birimleri yalnızca gösterimde.
import { useEffect, useState } from "preact/hooks";

export type Units = "si" | "us";
export type Quantity = "len" | "alt" | "dist" | "speed" | "mass" | "force" | "area" | "temp" | "small";

const TABLE: Record<Quantity, { si: string; us: string; k: number; off?: number }> = {
  len: { si: "m", us: "in", k: 1 / 0.0254 },
  small: { si: "mm", us: "in", k: 1 / 25.4 },
  alt: { si: "m", us: "ft", k: 1 / 0.3048 },
  dist: { si: "km", us: "mi", k: 1 / 1.609344 },
  speed: { si: "m/s", us: "mph", k: 1 / 0.44704 },
  mass: { si: "kg", us: "lb", k: 1 / 0.45359237 },
  force: { si: "N", us: "lbf", k: 1 / 4.4482216152605 },
  area: { si: "m²", us: "ft²", k: 1 / 0.09290304 },
  temp: { si: "°C", us: "°F", k: 1.8, off: 32 },
};

const KEY = "gr343.units";
let current: Units = (() => {
  try {
    return localStorage.getItem(KEY) === "us" ? "us" : "si";
  } catch {
    return "si";
  }
})();
const subs = new Set<() => void>();

export function useUnits(): [Units, (u: Units) => void] {
  const [, bump] = useState(0);
  useEffect(() => {
    const f = () => bump((n) => n + 1);
    subs.add(f);
    return () => void subs.delete(f);
  }, []);
  return [
    current,
    (u) => {
      current = u;
      try {
        localStorage.setItem(KEY, u);
      } catch {
        /* yalnızca bu oturum */
      }
      subs.forEach((f) => f());
    },
  ];
}

/** Bileşen içinde birim dönüştürücü; birim değişince bileşen yenilenir */
export function useQ() {
  const [u] = useUnits();
  return {
    u: (q: Quantity) => TABLE[q][u],
    v: (q: Quantity, si: number) => (u === "us" ? si * TABLE[q].k + (TABLE[q].off ?? 0) : si),
    f: (q: Quantity, si: number | null | undefined, d: number) => (si == null || !Number.isFinite(si) ? "—" : `${(u === "us" ? si * TABLE[q].k + (TABLE[q].off ?? 0) : si).toFixed(d).replace("-", "−")} ${TABLE[q][u]}`),
  };
}

const parse = (s: string) => (s.trim() === "" ? NaN : Number(s.replace(",", ".").replace("−", "-")));
const show = (si: string, q?: Quantity) => {
  if (!q || current === "si") return si;
  const v = parse(si);
  return Number.isFinite(v) ? String(+(v * TABLE[q].k + (TABLE[q].off ?? 0)).toPrecision(6)) : si;
};

interface NumProps {
  label?: string;
  /** SI metin */
  value: string;
  set: (si: string) => void;
  q?: Quantity;
  unit?: string;
  placeholder?: string;
  optional?: boolean;
  disabled?: boolean;
  bare?: boolean;
  ariaLabel?: string;
}

/** Sayı girişi: metni SI'ye çevirip yazar; odakta kullanıcının yazdığı metin korunur */
export function Num({ label, value, set, q, unit, placeholder, optional, disabled, bare, ariaLabel }: NumProps) {
  const [u] = useUnits();
  const [text, setText] = useState<string | null>(null);
  useEffect(() => setText(null), [u]);
  const shown = text ?? show(value, q);
  const bad = shown.trim() === "" ? !optional : !Number.isFinite(parse(shown));
  const suffix = unit ?? (q ? TABLE[q][u] : "");
  const input = (
    <input
      inputMode="decimal"
      aria-label={ariaLabel}
      class={bad ? "invalid" : undefined}
      disabled={disabled}
      value={shown}
      placeholder={placeholder}
      onInput={(e) => {
        const s = e.currentTarget.value;
        setText(s);
        const v = parse(s);
        set(!q || u === "si" || !Number.isFinite(v) ? s : String(+((v - (TABLE[q].off ?? 0)) / TABLE[q].k).toPrecision(10)));
      }}
      onBlur={() => setText(null)}
    />
  );
  if (bare) return input;
  return (
    <label class="field">
      <span>
        {label}
        {suffix && ` [${suffix}]`}
      </span>
      {input}
    </label>
  );
}
