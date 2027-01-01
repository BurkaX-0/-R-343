// Akış görselleştirme: profil çevresinde hız / basınç / sıcaklık alanı,
// akış çizgileri ve yüzey boyunca ısı taşınımı.
import { Bands, SolveError } from "./notice";
import { useEffect, useRef, useState } from "preact/hooks";
import { AirfoilData } from "./api";
import { Strings } from "./i18n";
import { Plot } from "./plot";
import { useField } from "./project";
import { Num, parseNum, useQ } from "./unitsys";
import { need } from "./drive";
import { useSolve } from "./useSolve";

interface FieldRes {
  window: [number, number, number, number];
  nx: number;
  ny: number;
  speed: (number | null)[];
  lines: [number, number][][];
}
interface HeatRes {
  re: number;
  airTemp: number;
  recoveryTemp: number;
  upper: [number, number][];
  lower: [number, number][];
  meanUpper: number;
  meanLower: number;
  nose: number;
  xtrUpper: number;
  loss: number | null;
}
type Layer = "speed" | "pressure" | "temperature";

const hex = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
// Tasarım paletinden: ardışık (hız, sıcaklık) ve sıfır merkezli (Cp) ölçekler
const SEQ = ["#1e2833", "#2a5c8a", "#7fa9c6", "#f3f5f6"].map(hex);
const HEAT = ["#1e2833", "#2a5c8a", "#e6eaed", "#e39a7d", "#d4461a"].map(hex);
const DIV = ["#173a5c", "#2a5c8a", "#a9c3d6", "#f3f5f6", "#eab39d", "#d4461a", "#7d260b"].map(hex);
export function ramp(stops: number[][], t: number): number[] {
  const x = Math.max(0, Math.min(1, t)) * (stops.length - 1);
  const i = Math.min(stops.length - 2, Math.floor(x));
  return stops[i].map((c, k) => Math.round(c + (x - i) * (stops[i + 1][k] - c)));
}
export const PALETTES = { seq: SEQ, heat: HEAT, div: DIV };
const css = (c: number[]) => `rgb(${c.join(",")})`;

export function ColorBar({ stops, lo, hi, unit, digits }: { stops: number[][]; lo: number; hi: number; unit: string; digits: number }) {
  const g = Array.from({ length: 13 }, (_, i) => css(ramp(stops, i / 12))).join(",");
  const f = (v: number) => v.toFixed(digits).replace("-", "−");
  return (
    <div class="colorbar">
      <span>{f(lo)}</span>
      <i style={{ background: `linear-gradient(90deg, ${g})` }} />
      <span>
        {f(hi)} {unit}
      </span>
    </div>
  );
}


export function FlowView({ t, foil, alpha, active }: { t: Strings; foil: AirfoilData; alpha: number; active: boolean }) {
  const [layer, setLayer] = useField<Layer>("flow.layer", "speed");
  const [showLines, setShowLines] = useField("flow.lines", true);
  const [cond, setCond] = useField("flow.cond", { chord: "0.25", speed: "20", altitude: "0", surface: "" });
  const canvas = useRef<HTMLCanvasElement>(null);
  const [probe, setProbe] = useState<{ x: number; y: number; v: number } | null>(null);
  const { res, error, busy } = useSolve<FieldRes>(t, "flow_field", () => ({ x: foil.x, y: foil.y, alpha }), [foil, alpha], active);
  const heat = useSolve<HeatRes>(t, "heat", () => ({ x: foil.x, y: foil.y, alpha, chord: need(cond.chord), speed: need(cond.speed), altitude: need(cond.altitude), surfaceTemp: cond.surface.trim() ? need(cond.surface) : undefined }), [foil, alpha, cond], active);

  const u = useQ();
  // Hız ve sıcaklık ölçeği ısı hesabının çözülmüş girdisinden
  const vinf = Number(heat.args?.speed ?? parseNum(cond.speed)) || 20;
  const air = heat.res?.airTemp ?? 15;
  // Katman değeri: hız [m/s], Cp, statik sıcaklık [°C] (izentropik: T + V²/2cp sabit)
  const value = (r: number) => (layer === "speed" ? u.v("speed", r * vinf) : layer === "pressure" ? 1 - r * r : u.v("temp", air + (vinf * vinf * (1 - r * r)) / (2 * 1004.7)));
  const vals = (res?.speed ?? []).filter((v): v is number => v != null).sort((a, b) => a - b);
  const q = (p: number) => vals[Math.floor(p * (vals.length - 1))] ?? 1;
  let [lo, hi] = [value(q(0.002)), value(q(0.998))];
  if (lo > hi) [lo, hi] = [hi, lo];
  if (layer === "pressure") {
    const m = Math.max(Math.abs(lo), Math.abs(hi));
    [lo, hi] = [-m, m];
  }
  const stops = layer === "speed" ? SEQ : layer === "pressure" ? DIV : HEAT;

  useEffect(() => {
    const c = canvas.current;
    if (!c || !res) return;
    c.width = res.nx;
    c.height = res.ny;
    const g = c.getContext("2d");
    if (!g) return;
    const im = g.createImageData(res.nx, res.ny);
    // Profil içindeki hücreler en yakın dış değeri alır; gövde çizimi üstünü örter
    const sp = [...res.speed];
    for (let pass = 0; pass < 3; pass++) {
      const old = [...sp];
      old.forEach((v, i) => {
        if (v != null) return;
        const near = [i % res.nx ? i - 1 : -1, (i + 1) % res.nx ? i + 1 : -1, i - res.nx, i + res.nx].map((k) => old[k]).filter((z): z is number => z != null);
        if (near.length) sp[i] = near.reduce((a, b) => a + b, 0) / near.length;
      });
    }
    sp.forEach((v, i) => {
      const rgb = v == null ? [243, 245, 246] : ramp(stops, (value(v) - lo) / (hi - lo || 1));
      im.data.set([...rgb, 255], 4 * i);
    });
    g.putImageData(im, 0, 0);
  }, [res, layer, lo, hi]);

  const w = res?.window ?? [-0.5, 1.6, -0.63, 0.63];
  const X = (x: number) => ((x - w[0]) / (w[1] - w[0])) * 1000;
  const Y = (y: number) => ((w[3] - y) / (w[1] - w[0])) * 1000;
  const H = ((w[3] - w[2]) / (w[1] - w[0])) * 1000;
  const path = (p: number[][]) => p.map((c, i) => `${i ? "L" : "M"}${X(c[0]).toFixed(1)} ${Y(c[1]).toFixed(1)}`).join("");
  const unit = layer === "speed" ? u.u("speed") : layer === "pressure" ? "Cp" : u.u("temp");
  const digits = layer === "speed" ? 1 : 2;
  const move = (e: PointerEvent) => {
    if (!res) return;
    const b = (e.currentTarget as Element).getBoundingClientRect();
    const [fx, fy] = [(e.clientX - b.left) / b.width, (e.clientY - b.top) / b.height];
    const v = res.speed[Math.min(res.ny - 1, Math.max(0, Math.floor(fy * res.ny))) * res.nx + Math.min(res.nx - 1, Math.max(0, Math.floor(fx * res.nx)))];
    setProbe(v == null ? null : { x: w[0] + fx * (w[1] - w[0]), y: w[3] - fy * (w[3] - w[2]), v });
  };
  const h = heat.res;
  return (
    <>
      <div class="seg flow-layers" role="radiogroup" aria-label={t.flowLayer}>
        {(["speed", "pressure", "temperature"] as Layer[]).map((l) => (
          <button key={l} role="radio" aria-checked={layer === l} onClick={() => setLayer(l)}>
            {t[`flow_${l}`]}
          </button>
        ))}
      </div>
      {error && <SolveError t={t} error={error} />}
      {busy && !res && <p class="note">{t.computing}</p>}
      {res && (
        <figure class="flow">
          <p class="plot-title">
            {foil.name}, α = {alpha.toFixed(1).replace("-", "−")}°: {t[`flow_${layer}`]}
          </p>
          <div class="flow-box" onPointerMove={move} onPointerLeave={() => setProbe(null)}>
            <canvas ref={canvas} role="img" aria-label={t[`flow_${layer}`]} />
            <svg viewBox={`0 0 1000 ${H}`} aria-hidden="true">
              {showLines && res.lines.map((l, i) => <path key={i} d={path(l)} class="stream" />)}
              <path d={`${path(foil.x.map((x, i) => [x, foil.y[i]]))}Z`} class="body" />
            </svg>
          </div>
          <figcaption>
            <ColorBar stops={stops} lo={lo} hi={hi} unit={unit} digits={digits} />
            <span>{probe ? `x/c ${probe.x.toFixed(2)}, y/c ${probe.y.toFixed(2)}: ${value(probe.v).toFixed(digits)} ${unit}`.replace(/-/g, "−") : t.flowHover}</span>
          </figcaption>
        </figure>
      )}
      <label class="check">
        <input type="checkbox" checked={showLines} onChange={(e) => setShowLines(e.currentTarget.checked)} />
        {t.streamlines}
      </label>
      <p class="note">{t.flowNote}</p>
      <h3>{t.heatTitle}</h3>
      <div class="flow-cond">
        <Num label={t.chord} q="len" value={cond.chord} set={(v) => setCond({ ...cond, chord: v })} />
        <Num label={t.speed} q="speed" value={cond.speed} set={(v) => setCond({ ...cond, speed: v })} />
        <Num label={t.altitude} q="alt" value={cond.altitude} set={(v) => setCond({ ...cond, altitude: v })} />
        <Num label={t.surfaceTemp} q="temp" optional placeholder={t.optional} value={cond.surface} set={(v) => setCond({ ...cond, surface: v })} />
      </div>
      {heat.error && heat.error !== error && <SolveError t={t} error={heat.error} />}
      {h && (
        <>
          <Plot
            title={`${t.heatCoef}, Re = ${(h.re / 1e6).toFixed(2)}·10⁶`}
            height={260}
            xLabel="x/c"
            yLabel="h [W/(m²·K)]"
            series={[
              { x: h.upper.map((p) => p[0]), y: h.upper.map((p) => p[1]), label: t.upperSurface },
              { x: h.lower.map((p) => p[0]), y: h.lower.map((p) => p[1]), color: "var(--test)", label: t.lowerSurface },
            ]}
          />
          <dl class="readout big four">
            <dt>{t.heatNose}</dt>
            <dd>{h.nose.toFixed(0)} W/(m²·K)</dd>
            <dt>{t.heatMean}</dt>
            <dd>{((h.meanUpper + h.meanLower) / 2).toFixed(0)} W/(m²·K)</dd>
            <dt>{t.recoveryTemp}</dt>
            <dd>{u.f("temp", h.recoveryTemp, 1)}</dd>
            <dt>{t.heatLoss}</dt>
            <dd>{h.loss != null ? `${h.loss.toFixed(0).replace("-", "−")} W/m` : "—"}</dd>
          </dl>
          <Bands t={t} untested={t.bandHeat} />
          <p class="note">{t.heatNote}</p>
        </>
      )}
    </>
  );
}
