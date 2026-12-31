// Hafif SVG grafik çizici: eşit eksen ölçeği ve ters y ekseni desteği.
import { useEffect, useRef, useState } from "preact/hooks";

let clipCounter = 0;

export interface Series {
  x: number[];
  y: number[];
  color?: string;
  width?: number;
  dash?: string;
  label?: string;
  /** Noktaları daire işaretleyiciyle göster */
  markers?: boolean;
  /** Çizgi çizme (yalnızca işaretleyici) */
  noLine?: boolean;
}

interface Props {
  /** Grafik başlığı: profil adı ve koşullar (ör. "NACA 2412 · α = 4°") */
  title?: string;
  series: Series[];
  xLabel?: string;
  yLabel?: string;
  invertY?: boolean;
  equalAspect?: boolean;
  height: number;
  xDomain?: [number, number];
  yDomain?: [number, number];
}

/** 1-2-5 dizisinden "güzel" tik aralığı */
function niceStep(span: number, target: number): number {
  const raw = span / Math.max(target, 1);
  const p = Math.pow(10, Math.floor(Math.log10(raw)));
  const f = raw / p;
  return (f < 1.5 ? 1 : f < 3.5 ? 2 : f < 7.5 ? 5 : 10) * p;
}

function ticks(lo: number, hi: number, target: number): number[] {
  const step = niceStep(hi - lo, target);
  const out: number[] = [];
  for (let v = Math.ceil(lo / step) * step; v <= hi + step * 1e-9; v += step) out.push(Math.abs(v) < step * 1e-9 ? 0 : v);
  return out;
}

function fmt(v: number, step: number): string {
  const d = Math.max(0, -Math.floor(Math.log10(step) + 1e-9));
  return v.toFixed(d).replace("-", "−");
}

function extent(series: Series[], key: "x" | "y"): [number, number] {
  let lo = Infinity;
  let hi = -Infinity;
  for (const s of series) for (const v of s[key]) if (Number.isFinite(v)) (lo = Math.min(lo, v)), (hi = Math.max(hi, v));
  if (!Number.isFinite(lo)) return [0, 1];
  if (hi - lo < 1e-12) return [lo - 0.5, hi + 0.5];
  const pad = (hi - lo) * 0.05;
  return [lo - pad, hi + pad];
}

export function Plot({ title, series, xLabel, yLabel, invertY, equalAspect, height, xDomain, yDomain }: Props) {
  const ref = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(600);
  const clipId = useRef(`plotclip${++clipCounter}`).current;
  useEffect(() => {
    if (!ref.current) return;
    const ro = new ResizeObserver((e) => e[0].contentRect.width > 0 && setWidth(Math.max(200, e[0].contentRect.width)));
    ro.observe(ref.current);
    return () => ro.disconnect();
  }, []);

  const m = { l: 52, r: 14, t: 20, b: 38 };
  const pw = width - m.l - m.r;
  const ph = height - m.t - m.b;
  let [x0, x1] = xDomain ?? extent(series, "x");
  let [y0, y1] = yDomain ?? extent(series, "y");
  if (equalAspect) {
    // Birim başına aynı piksel: dar olan ekseni genişlet
    const sx = pw / (x1 - x0);
    const sy = ph / (y1 - y0);
    if (sx < sy) {
      const c = (y0 + y1) / 2;
      const half = ph / sx / 2;
      [y0, y1] = [c - half, c + half];
    } else {
      const c = (x0 + x1) / 2;
      const half = pw / sy / 2;
      [x0, x1] = [c - half, c + half];
    }
  }
  const X = (v: number) => m.l + ((v - x0) / (x1 - x0)) * pw;
  const Y = (v: number) => (invertY ? m.t + ((v - y0) / (y1 - y0)) * ph : m.t + ph - ((v - y0) / (y1 - y0)) * ph);
  const xt = ticks(x0, x1, Math.max(3, Math.floor(pw / 80)));
  const yt = ticks(y0, y1, Math.max(3, Math.floor(ph / 40)));
  const xs = xt.length > 1 ? xt[1] - xt[0] : 1;
  const ys = yt.length > 1 ? yt[1] - yt[0] : 1;

  return (
    <div ref={ref} class="plot">
      {title && <p class="plot-title">{title}</p>}
      <svg width={width} height={height} viewBox={`0 0 ${width} ${height}`} role="img" aria-label={yLabel && xLabel ? `${yLabel} – ${xLabel}` : undefined}>
        <g class="grid">
          {xt.map((v) => (
            <line key={`x${v}`} x1={X(v)} x2={X(v)} y1={m.t} y2={m.t + ph} class={v === 0 ? "zero" : undefined} />
          ))}
          {yt.map((v) => (
            <line key={`y${v}`} x1={m.l} x2={m.l + pw} y1={Y(v)} y2={Y(v)} class={v === 0 ? "zero" : undefined} />
          ))}
        </g>
        <rect class="plot-frame" x={m.l} y={m.t} width={pw} height={ph} />
        <g class="ticks">
          {xt.map((v) => (
            <text key={`tx${v}`} x={X(v)} y={m.t + ph + 15} text-anchor="middle">
              {fmt(v, xs)}
            </text>
          ))}
          {yt.map((v) => (
            <text key={`ty${v}`} x={m.l - 6} y={Y(v) + 4} text-anchor="end">
              {fmt(v, ys)}
            </text>
          ))}
        </g>
        <clipPath id={clipId}>
          <rect x={m.l} y={m.t} width={pw} height={ph} />
        </clipPath>
        <g clip-path={`url(#${clipId})`}>
          {series.map((s, i) => (
            <g key={i}>
              {!s.noLine && (
                <polyline
                  fill="none"
                  stroke={s.color ?? "var(--data)"}
                  stroke-width={s.width ?? 1.5}
                  stroke-dasharray={s.dash}
                  stroke-linejoin="round"
                  points={s.x
                    .map((v, k) => (Number.isFinite(v) && Number.isFinite(s.y[k]) ? `${X(v).toFixed(1)},${Y(s.y[k]).toFixed(1)}` : ""))
                    .filter(Boolean)
                    .join(" ")}
                />
              )}
              {s.markers &&
                s.x.map((v, k) =>
                  Number.isFinite(v) && Number.isFinite(s.y[k]) ? (
                    <circle key={k} cx={X(v)} cy={Y(s.y[k])} r={2.6} fill="#fff" stroke={s.color ?? "var(--data)"} stroke-width={1.3} />
                  ) : null,
                )}
            </g>
          ))}
        </g>
        {xLabel && (
          <text class="axis-label" x={m.l + pw} y={height - 4} text-anchor="end">
            {xLabel}
          </text>
        )}
        {yLabel && (
          <text class="axis-label" x={4} y={12}>
            {yLabel}
          </text>
        )}
        {series.some((s) => s.label) && (
          <g class="legend">
            {series
              .filter((s) => s.label)
              .map((s, i) => (
                <g key={i} transform={`translate(${m.l + pw - 120}, ${m.t + 14 + i * 16})`}>
                  <line x1={0} x2={22} y1={-4} y2={-4} stroke={s.color ?? "var(--data)"} stroke-width={s.width ?? 1.5} stroke-dasharray={s.dash} />
                  <text x={28} y={0}>
                    {s.label}
                  </text>
                </g>
              ))}
          </g>
        )}
      </svg>
    </div>
  );
}
