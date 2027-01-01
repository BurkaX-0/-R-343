// Bağımlılıksız 3D görünüm: dörtgen ağ, dik izdüşüm, ressam algoritması.
// Fareyle sürükleyerek döndürülür; paneller isteğe bağlı değerle renklenir.
import { useEffect, useRef, useState } from "preact/hooks";

interface Props {
  /** (nc+1)×(ns+1) ızgara noktaları, satır = veter istasyonu */
  pts?: number[][];
  nc?: number;
  ns?: number;
  /** Ya da serbest dörtgenler (çok yüzeyli uçak); `values` aynı sırada */
  quads?: number[][][];
  /** panel başına değer (i·ns + j), renk için */
  values?: number[];
  /** Renk ölçeği duraklarına eşlenen 0–1 değer; yoksa tek renkli |değer| */
  color?: (v: number) => string;
  /** Akış çizgileri (panellerle aynı eksenlerde) */
  lines?: number[][][];
  height: number;
  label: string;
  resetLabel: string;
}

const LIGHT = [0xe6, 0xea, 0xed];
const DATA = [0x2a, 0x5c, 0x8a];
const mix = (t: number) => `rgb(${LIGHT.map((c, k) => Math.round(c + (DATA[k] - c) * t)).join(",")})`;

export function View3D({ pts = [], nc = 0, ns = 0, quads: freeQuads, values, color, lines = [], height: base, label, resetLabel }: Props) {
  const [az, setAz] = useState(235);
  const [el, setEl] = useState(38);
  const drag = useRef<{ x: number; y: number; az: number; el: number } | null>(null);
  // Çizim kutunun gerçek genişliğine sığdırılır
  const box = useRef<HTMLElement>(null);
  const [width, setWidth] = useState(640);
  useEffect(() => {
    if (!box.current) return;
    const ro = new ResizeObserver((r) => r[0].contentRect.width > 0 && setWidth(Math.max(200, r[0].contentRect.width)));
    ro.observe(box.current);
    return () => ro.disconnect();
  }, []);

  const height = Math.round(base * Math.min(1.5, Math.max(1, width / 800)));

  const a = (az * Math.PI) / 180;
  const e = (el * Math.PI) / 180;
  // Kamera yönü (hedeften kameraya) w; sağ u = z × w; yukarı v = w × u
  const w = [Math.cos(e) * Math.cos(a), Math.cos(e) * Math.sin(a), Math.sin(e)];
  const ul = Math.hypot(w[1], w[0]) || 1;
  const u = [-w[1] / ul, w[0] / ul, 0];
  const v = [w[1] * u[2] - w[2] * u[1], w[2] * u[0] - w[0] * u[2], w[0] * u[1] - w[1] * u[0]];
  const dot = (p: number[], q: number[]) => p[0] * q[0] + p[1] * q[1] + p[2] * q[2];

  const p3 = (p: number[]) => [dot(p, u), dot(p, v), dot(p, w)];
  const proj = freeQuads ? freeQuads.flat().map(p3) : pts.map(p3);
  const fit = lines.length ? [...proj, ...lines.flat().map(p3)] : proj;
  const us = fit.map((p) => p[0]);
  const vs = fit.map((p) => p[1]);
  const [u0, u1, v0, v1] = [Math.min(...us), Math.max(...us), Math.min(...vs), Math.max(...vs)];
  const pad = 16;
  const sc = Math.min((width - 2 * pad) / (u1 - u0 || 1), (height - 2 * pad) / (v1 - v0 || 1));
  const ox = (width - sc * (u1 - u0)) / 2;
  const oy = (height - sc * (v1 - v0)) / 2;
  const sx = (p: number[]) => ox + sc * (p[0] - u0);
  const sy = (p: number[]) => height - oy - sc * (p[1] - v0);

  // Hücum kenarındaki tekil değerler ölçeği bastırmasın: 95. yüzdelik
  const vmax = values && values.length ? values.map(Math.abs).sort((p, q) => p - q)[Math.floor(0.95 * (values.length - 1))] || 1 : 1;
  const idx = (i: number, j: number) => i * (ns + 1) + j;
  const quads: { d: string; depth: number; fill: string; line?: boolean }[] = [];
  const push = (c: number[][], value: number | undefined) => {
    const depth = c.reduce((s, p) => s + p[2], 0) / 4;
    const val = value != null ? Math.sqrt(Math.min(1, Math.abs(value) / vmax)) : 0;
    quads.push({ d: `M${c.map((p) => `${sx(p).toFixed(1)},${sy(p).toFixed(1)}`).join("L")}Z`, depth, fill: color && value != null ? color(value) : mix(0.08 + 0.85 * val) });
  };
  if (freeQuads) for (let k = 0; k < freeQuads.length; k++) push(proj.slice(4 * k, 4 * k + 4), values?.[k]);
  else
    for (let i = 0; i < nc; i++)
      for (let j = 0; j < ns; j++) push([idx(i, j), idx(i, j + 1), idx(i + 1, j + 1), idx(i + 1, j)].map((k) => proj[k]), values?.[i * ns + j]);
  // Çizgiler kısa parçalar hâlinde panellerle birlikte derinliğe göre sıralanır
  for (const l of lines) {
    const q = l.map(p3);
    for (let i = 0; i + 1 < q.length; i += 2) {
      const c = q.slice(i, i + 3);
      quads.push({ d: `M${c.map((p) => `${sx(p).toFixed(1)},${sy(p).toFixed(1)}`).join("L")}`, depth: c.reduce((s, p) => s + p[2], 0) / c.length, fill: "none", line: true });
    }
  }
  quads.sort((p, q) => p.depth - q.depth);

  const onDown = (ev: PointerEvent) => {
    drag.current = { x: ev.clientX, y: ev.clientY, az, el };
    (ev.currentTarget as Element).setPointerCapture(ev.pointerId);
  };
  const onMove = (ev: PointerEvent) => {
    const d = drag.current;
    if (!d) return;
    setAz(d.az - (ev.clientX - d.x) * 0.5);
    setEl(Math.max(-89, Math.min(89, d.el + (ev.clientY - d.y) * 0.5)));
  };
  const onKey = (ev: KeyboardEvent) => {
    const k: Record<string, [number, number]> = { ArrowLeft: [5, 0], ArrowRight: [-5, 0], ArrowUp: [0, 5], ArrowDown: [0, -5] };
    const m = k[ev.key];
    if (!m) return;
    ev.preventDefault();
    setAz((x) => x + m[0]);
    setEl((x) => Math.max(-89, Math.min(89, x + m[1])));
  };

  return (
    <figure class="view3d" ref={box}>
      <svg
        viewBox={`0 0 ${width} ${height}`}
        width="100%"
        height={height}
        role="img"
        aria-label={label}
        tabIndex={0}
        onPointerDown={onDown}
        onPointerMove={onMove}
        onPointerUp={() => (drag.current = null)}
        onKeyDown={onKey}
      >
        {quads.map((q, k) => (
          <path key={k} d={q.d} fill={q.fill} stroke={q.line ? "var(--data)" : "var(--wire)"} stroke-width={q.line ? 0.9 : 0.35} stroke-linejoin="round" />
        ))}
      </svg>
      <figcaption>
        {label}
        <button class="link" onClick={() => (setAz(235), setEl(38))}>
          {resetLabel}
        </button>
      </figcaption>
    </figure>
  );
}
