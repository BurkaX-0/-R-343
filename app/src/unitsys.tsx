// Birim sistemi: proje her zaman SI saklar; ABD birimleri yalnızca gösterimde.
import { useEffect, useRef, useState } from "preact/hooks";

export type Units = "si" | "us";
export type Quantity = "len" | "alt" | "dist" | "speed" | "mass" | "force" | "area" | "temp" | "dtemp" | "gram" | "climb" | "wingload" | "diskload" | "inertia";

const TABLE: Record<Quantity, { si: string; us: string; k: number; off?: number }> = {
  len: { si: "m", us: "in", k: 1 / 0.0254 },
  alt: { si: "m", us: "ft", k: 1 / 0.3048 },
  dist: { si: "km", us: "mi", k: 1 / 1.609344 },
  speed: { si: "m/s", us: "mph", k: 1 / 0.44704 },
  mass: { si: "kg", us: "lb", k: 1 / 0.45359237 },
  force: { si: "N", us: "lbf", k: 1 / 4.4482216152605 },
  area: { si: "m²", us: "ft²", k: 1 / 0.09290304 },
  temp: { si: "°C", us: "°F", k: 1.8, off: 32 },
  /** sıcaklık farkı */
  dtemp: { si: "K", us: "°F", k: 1.8 },
  gram: { si: "g", us: "oz", k: 1 / 28.349523125 },
  climb: { si: "m/s", us: "ft/min", k: 60 / 0.3048 },
  wingload: { si: "g/dm²", us: "oz/ft²", k: 9.290304 / 28.349523125 },
  diskload: { si: "kg/m²", us: "lb/ft²", k: 0.09290304 / 0.45359237 },
  inertia: { si: "kg·m²", us: "slug·ft²", k: 0.7375621493 },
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

/** Ondalık virgül ve tipografik eksi kabul edilir; boş metin sayı değildir (NaN) */
export const parseNum = (s: string): number => {
  const v = String(s).trim().replace(",", ".").replace(/−/g, "-");
  // Number() onaltılık (0x10) ve "Infinity" yazımını da kabul eder
  return /^[+-]?(\d+\.?\d*|\.\d+)(e[+-]?\d+)?$/i.test(v) ? Number(v) : NaN;
};
/** Bileşen dışında (hata iletileri) seçili birimle gösterim */
export const inUnits = (q: Quantity, si: number): [number, string] => [current === "us" ? si * TABLE[q].k + (TABLE[q].off ?? 0) : si, TABLE[q][current]];
const show = (si: string, q?: Quantity, digits = 5) => {
  if (!q || current === "si") return si;
  const v = parseNum(si);
  return Number.isFinite(v) ? String(+(v * TABLE[q].k + (TABLE[q].off ?? 0)).toPrecision(digits)) : si;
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
  step?: number;
  /** SI değeri kabul ölçütü */
  ok?: (v: number) => boolean;
  hint?: string;
  onDone?: () => void;
}

/** Sayı girişi: metni SI'ye çevirip yazar; odakta kullanıcının yazdığı metin korunur */
export function Num({ label, value, set, q, unit, placeholder, optional, disabled, bare, ariaLabel, step, ok, hint, onDone }: NumProps) {
  const [u] = useUnits();
  const [text, setText] = useState<string | null>(null);
  // Alan başka yoldan değiştiyse (geri al, dosya açma) yazılan metin geçersizdir
  const wrote = useRef(value);
  useEffect(() => setText(null), [u]);
  const shown = text != null && wrote.current === value ? text : show(value, q, bare ? 4 : 5);
  const v = parseNum(shown);
  const toSi = (x: number) => (!q || u === "si" ? x : +((x - (TABLE[q].off ?? 0)) / TABLE[q].k).toPrecision(10));
  const bad = shown.trim() === "" ? !optional : !Number.isFinite(v) || (ok != null && !ok(toSi(v)));
  const suffix = unit ?? (q ? TABLE[q][u] : "");
  const write = (s: string) => {
    const x = parseNum(s);
    const si = !q || u === "si" || !Number.isFinite(x) ? s : String(toSi(x));
    wrote.current = si;
    setText(s);
    set(si);
  };
  const input = (
    <input
      inputMode="decimal"
      aria-label={ariaLabel}
      aria-invalid={bad || undefined}
      class={bad ? "invalid" : undefined}
      disabled={disabled}
      value={shown}
      placeholder={placeholder}
      onInput={(e) => write(e.currentTarget.value)}
      onKeyDown={(e) => {
        const d = e.key === "ArrowUp" ? 1 : e.key === "ArrowDown" ? -1 : 0;
        if (!step || !d || !Number.isFinite(v)) return;
        e.preventDefault();
        const next = String(+(v + d * step).toPrecision(10));
        if (!ok || ok(toSi(Number(next)))) write(next);
      }}
      onBlur={() => (setText(null), onDone?.())}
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
      {hint && <small class="hint">{hint}</small>}
    </label>
  );
}

interface NumVProps extends Omit<NumProps, "value" | "set" | "ok" | "optional" | "onDone"> {
  value: number;
  set: (v: number) => void;
  min?: number;
  max?: number;
  integer?: boolean;
}

/** Sayı tutan alanlar: geçersiz ya da sınır dışı metin yazılmaz, odaktan çıkınca son geçerli değer döner */
export function NumV({ value, set, min = -Infinity, max = Infinity, integer, ...rest }: NumVProps) {
  const [draft, setDraft] = useState<{ s: string; at: number } | null>(null);
  const ok = (v: number) => v >= min && v <= max && (!integer || Number.isInteger(v));
  const range = Number.isFinite(min) && Number.isFinite(max) && !rest.q ? `${min}–${max}` : undefined;
  const out = draft != null && draft.at === value && !ok(parseNum(draft.s));
  return (
    <Num
      {...rest}
      value={draft && draft.at === value ? draft.s : String(value)}
      ok={ok}
      hint={rest.hint ?? (out ? range : undefined)}
      set={(s) => {
        const v = parseNum(s);
        const good = Number.isFinite(v) && ok(v);
        setDraft({ s, at: good ? v : value });
        if (good) set(v);
      }}
      onDone={() => setDraft(null)}
    />
  );
}
