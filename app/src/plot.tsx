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
  // Sabit seri: yuvarlama gürültüsü eksene yayılmasın
  const size = Math.max(Math.abs(lo), Math.abs(hi));
  if (hi - lo <= 1e-6 * size) return [lo - (0.1 * size || 0.5), hi + (0.1 * size || 0.5)];
  const pad = (hi - lo) * 0.05;
  return [lo - pad, hi + pad];
}

/** Sonlu olmayan noktada çizgi kesilir, boşluk düz çizgiyle geçilmez */
function trace(s: Series, X: (v: number) => number, Y: (v: number) => number): string {
  let d = "";
  let pen = "M";
  s.x.forEach((v, k) => {
    if (Number.isFinite(v) && Number.isFinite(s.y[k])) {
      d += `${pen}${X(v).toFixed(1)},${Y(s.y[k]).toFixed(1)}`;
      pen = "L";
    } else pen = "M";
  });
  return d;
}

export function Plot({ title, series, xLabel, yLabel, invertY, equalAspect, height: base, xDomain, yDomain }: Props) {
  const ref = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(600);
  const clipId = useRef(`plotclip${++clipCounter}`).current;
  useEffect(() => {
    if (!ref.current) return;
    const ro = new ResizeObserver((e) => e[0].contentRect.width > 0 && setWidth(Math.max(200, e[0].contentRect.width)));
    ro.observe(ref.current);
    return () => ro.disconnect();
  }, []);

  // Gösterge verinin üstüne binmesin diye çerçevenin üstünde, sığmazsa alt satıra geçer
  const named = series.filter((s) => s.label);
  const legend: { s: Series; x: number; row: number }[] = [];
  const left = 24 + 6 * (yLabel?.length ?? 0);
  let [lx, row] = [left, 0];
  for (const s of named) {
    const w = 40 + 5.8 * s.label!.length;
    if (lx > left && lx + w > width) [lx, row] = [left, row + 1];
    legend.push({ s, x: lx, row });
    lx += w;
  }
  // Geniş pencerede grafik yassılmasın
  const height = Math.round(base * Math.min(1.5, Math.max(1, width / 800)));
  const m = { l: 52, r: 14, t: 20 + 15 * row, b: 38 };
  const ph = height - m.t - m.b;
  let [x0, x1] = xDomain ?? extent(series, "x");
  let [y0, y1] = yDomain ?? extent(series, "y");
  const yTicks = () => ticks(y0, y1, Math.min(9, Math.max(3, Math.floor(ph / 40))));
  const stepOf = (v: number[]) => (v.length > 1 ? v[1] - v[0] : 1);
  if (!equalAspect) {
    // Uzun sayılar (ör. Re) soldan kesilmesin
    const v = yTicks();
    m.l = Math.max(52, 12 + 6.4 * Math.max(0, ...v.map((x) => fmt(x, stepOf(v)).length)));
  }
  const pw = width - m.l - m.r;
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
  const xt = ticks(x0, x1, Math.min(12, Math.max(3, Math.floor(pw / 80))));
  const yt = yTicks();
  const xs = stepOf(xt);
  const ys = stepOf(yt);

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
                <path
                  fill="none"
                  stroke={s.color ?? "var(--data)"}
                  stroke-width={s.width ?? 1.5}
                  stroke-dasharray={s.dash}
                  stroke-linejoin="round"
                  d={trace(s, X, Y)}
                />
              )}
              {s.markers &&
                s.x.map((v, k) =>
                  Number.isFinite(v) && Number.isFinite(s.y[k]) ? (
                    <circle key={k} cx={X(v)} cy={Y(s.y[k])} r={2.6} fill="var(--paper)" stroke={s.color ?? "var(--data)"} stroke-width={1.3} />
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
        {legend.length > 0 && (
          <g class="legend">
            {legend.map(({ s, x, row }, i) => (
              <g key={i} transform={`translate(${x}, ${12 + row * 15})`}>
                {s.noLine ? <circle cx={11} cy={-4} r={2.6} fill="var(--paper)" stroke={s.color ?? "var(--data)"} stroke-width={1.3} /> : <line x1={0} x2={22} y1={-4} y2={-4} stroke={s.color ?? "var(--data)"} stroke-width={s.width ?? 1.5} stroke-dasharray={s.dash} />}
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
