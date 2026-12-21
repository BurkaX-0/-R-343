// Kanat çalışma alanı: bölüm tablosu, planform ve 3D görünüm, VLM sonuçları.
import { useEffect, useRef, useState } from "preact/hooks";
import { call } from "./api";
import { Plot, Series } from "./plot";
import { View3D } from "./view3d";
import { Strings } from "./i18n";

const num = (v: number, d: number) => v.toFixed(d).replace("-", "\u2212");
const parseNum = (s: string) => Number(String(s).trim().replace(",", "."));

interface Row {
  y: string;
  chord: string;
  offset: string;
  dihedral: string;
  twist: string;
  airfoil: string;
}

type Method = "vlm" | "vlm_visc" | "llt";

interface WingPoint {
  alpha: number;
  cl: number;
  cdi: number;
  cdv?: number;
  cd?: number;
  cm: number;
  e: number | null;
  converged: boolean;
  clipped?: boolean;
  stalled?: number;
}

interface WingResult {
  reference: { area: number; span: number; mac: number; macXle: number; macY: number; aspectRatio: number; sweepC4: number };
  xRef: number;
  panels: number;
  mesh: { nc: number; ns: number; pts: number[][] };
  points: WingPoint[];
  span: { alpha: number; y: number[]; cl: number[]; clc: number[]; ai: number[]; cd?: number[]; clMax?: number[]; stalled?: boolean[] };
  method: Method;
  mach: number;
  polars: { airfoil: string; re: number[]; clMax: number[] }[];
  dcp: number[];
}

const DEFAULT_ROWS: Row[] = [
  { y: "0", chord: "0.30", offset: "0", dihedral: "3", twist: "0", airfoil: "2412" },
  { y: "0.6", chord: "0.26", offset: "0.02", dihedral: "3", twist: "-1", airfoil: "2412" },
  { y: "1.0", chord: "0.16", offset: "0.08", dihedral: "3", twist: "-2", airfoil: "2412" },
];

/** "2412" → NACA, başka metin → kütüphane kimliği, boş → düz levha */
const airfoilSpec = (s: string) => {
  const v = s.trim();
  if (!v) return "";
  return /^\d{4,5}$/.test(v) ? `naca:${v}` : `lib:${v}`;
};

export function WingWorkspace({ t }: { t: Strings }) {
  const [rows, setRows] = useState<Row[]>(DEFAULT_ROWS);
  const [nc, setNc] = useState(16);
  const [nHalf, setNHalf] = useState(20);
  const [aFrom, setAFrom] = useState(-4);
  const [aTo, setATo] = useState(12);
  const [aStep, setAStep] = useState(2);
  const [spanAlpha, setSpanAlpha] = useState(4);
  const [method, setMethod] = useState<Method>("vlm");
  const [speed, setSpeed] = useState(20);
  const [altitude, setAltitude] = useState(0);
  const [ncrit, setNcrit] = useState(9);
  const [xfoilMode, setXfoilMode] = useState(false);
  const [res, setRes] = useState<WingResult | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const req = useRef(0);

  const setCell = (i: number, k: keyof Row, v: string) => setRows((rs) => rs.map((r, j) => (j === i ? { ...r, [k]: v } : r)));
  const addRow = () =>
    setRows((rs) => {
      const last = rs[rs.length - 1];
      const prev = rs[rs.length - 2] ?? last;
      const dy = parseNum(last.y) - parseNum(prev.y) || 0.5;
      return [...rs, { ...last, y: String(+(parseNum(last.y) + dy).toFixed(4)) }];
    });
  const removeRow = (i: number) => setRows((rs) => (rs.length > 2 ? rs.filter((_, j) => j !== i) : rs));

  useEffect(() => {
    const id = ++req.current;
    const timer = setTimeout(() => {
      const sections = rows.map((r) => ({
        y: parseNum(r.y),
        chord: parseNum(r.chord),
        offset: parseNum(r.offset),
        dihedral: parseNum(r.dihedral),
        twist: parseNum(r.twist),
        airfoil: airfoilSpec(r.airfoil),
      }));
      if (sections.some((s) => [s.y, s.chord, s.offset, s.dihedral, s.twist].some((v) => !Number.isFinite(v)))) {
        setError(t.wingInvalidNumber);
        return;
      }
      const alphas: number[] = [];
      for (let a = aFrom; a <= aTo + 1e-9 && alphas.length < 60 && aStep > 0; a += aStep) alphas.push(Math.round(a * 1000) / 1000);
      setBusy(true);
      call<WingResult>("wing_solve", { sections, nc, nHalf, alphas, spanAlpha, method, speed, altitude, ncrit, xfoilMode })
        .then((r) => id === req.current && (setRes(r), setError(null)))
        .catch((e) => id === req.current && setError(String(e.message ?? e)))
        .finally(() => id === req.current && setBusy(false));
    }, 300);
    return () => clearTimeout(timer);
  }, [rows, nc, nHalf, aFrom, aTo, aStep, spanAlpha, method, speed, altitude, ncrit, xfoilMode]);

  // ---- planform (üstten): hücum ve firar kenarı, iki yarı ----
  const planform: Series[] = [];
  const secs = rows.map((r) => ({ y: parseNum(r.y), c: parseNum(r.chord), o: parseNum(r.offset) }));
  if (secs.every((s) => Number.isFinite(s.y + s.c + s.o))) {
    const half = (sg: number) => {
      const xs = [...secs.map((s) => s.o), ...secs.slice().reverse().map((s) => s.o + s.c), secs[0].o];
      const ys = [...secs.map((s) => sg * s.y), ...secs.slice().reverse().map((s) => sg * s.y), 0];
      return { x: ys, y: xs.map((x) => -x), color: "var(--ink)", width: 1.3 } as Series;
    };
    planform.push(half(1), half(-1));
    for (const s of secs) {
      planform.push({ x: [s.y, s.y], y: [-s.o, -(s.o + s.c)], color: "var(--ink-2)", width: 0.8, dash: "3 3" });
      planform.push({ x: [-s.y, -s.y], y: [-s.o, -(s.o + s.c)], color: "var(--ink-2)", width: 0.8, dash: "3 3" });
    }
    if (res) {
      const r = res.reference;
      planform.push({ x: [r.macY, r.macY], y: [-r.macXle, -(r.macXle + r.mac)], color: "var(--test)", width: 2, label: "MAC" });
      planform.push({ x: [0], y: [-res.xRef], color: "var(--test)", markers: true, noLine: true, label: t.momentRef });
    }
  }

  // ---- sonuç grafikleri ----
  const pts = res?.points ?? [];
  const col = "var(--data)";
  const spanSeries: Series[] = [];
  if (res) {
    const r = res.reference;
    const cur = res.points.find((p) => Math.abs(p.alpha - res.span.alpha) < 1e-9);
    spanSeries.push({ x: res.span.y, y: res.span.cl, color: col, width: 1.6, label: t.localCl });
    spanSeries.push({ x: res.span.y, y: res.span.clc, color: "var(--ink)", width: 1.2, dash: "5 3", label: "cl·c / MAC" });
    if (res.span.clMax) {
      spanSeries.push({ x: res.span.y, y: res.span.clMax, color: "var(--test)", width: 1.2, dash: "6 3", label: t.localClMax });
      const st = res.span.stalled ?? [];
      const sy = res.span.y.filter((_, k) => st[k]);
      if (sy.length) spanSeries.push({ x: sy, y: res.span.cl.filter((_, k) => st[k]), color: "var(--test)", markers: true, noLine: true, label: t.stalledStations });
    }
    if (cur) {
      // Aynı CL'deki eliptik dağılım: cl·c/MAC = 4·S·CL/(π·b·MAC)·√(1−(2y/b)²)
      const ys = Array.from({ length: 81 }, (_, k) => -r.span / 2 + (r.span * k) / 80);
      const k0 = (4 * r.area * cur.cl) / (Math.PI * r.span * r.mac);
      spanSeries.push({ x: ys, y: ys.map((y) => k0 * Math.sqrt(Math.max(0, 1 - (2 * y / r.span) ** 2))), color: "var(--ink-2)", width: 1, dash: "1 3", label: t.ellipticRef });
    }
  }
  const cur = res?.points.find((p) => Math.abs(p.alpha - (res?.span.alpha ?? NaN)) < 1e-9);
  const viscousRes = !!res && res.method !== "vlm";
  const summary = (() => {
    if (!viscousRes || !res) return null;
    const ok = res.points.filter((p) => p.converged);
    if (!ok.length) return null;
    const best = ok.reduce((m, p) => (p.cl > m.cl ? p : m));
    const st = ok.find((p) => (p.stalled ?? 0) > 0);
    const atEnd = best.alpha === Math.max(...ok.map((p) => p.alpha));
    return { clMax: best.cl, alphaClMax: best.alpha, firstStall: st ? st.alpha : null, atEnd };
  })();

  return (
    <div class="workspace">
      <aside class="inputs wide">
        <section>
          <h3>{t.wingSections}</h3>
          <div class="table-wrap">
            <table class="sections">
              <colgroup>
                <col style={{ width: "13%" }} />
                <col style={{ width: "14%" }} />
                <col style={{ width: "15%" }} />
                <col style={{ width: "14%" }} />
                <col style={{ width: "14%" }} />
                <col style={{ width: "24%" }} />
                <col style={{ width: "6%" }} />
              </colgroup>
              <thead>
                <tr>
                  <th>y [m]</th>
                  <th>{t.chord} [m]</th>
                  <th>{t.offsetLe} [m]</th>
                  <th title={t.dihedral}>{t.dihedralShort} [°]</th>
                  <th title={t.twist}>{t.twistShort} [°]</th>
                  <th>{t.airfoil}</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {rows.map((r, i) => (
                  <tr key={i}>
                    {(["y", "chord", "offset", "dihedral", "twist", "airfoil"] as (keyof Row)[]).map((k) => (
                      <td key={k}>
                        <input
                          aria-label={`${k} ${i + 1}`}
                          inputMode={k === "airfoil" ? "text" : "decimal"}
                          value={r[k]}
                          disabled={k === "y" && i === 0}
                          onInput={(e) => setCell(i, k, e.currentTarget.value)}
                        />
                      </td>
                    ))}
                    <td>
                      <button class="link" disabled={rows.length <= 2} onClick={() => removeRow(i)} aria-label={`${t.remove} ${i + 1}`}>
                        ×
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <button class="plain" onClick={addRow}>
            {t.addSection}
          </button>
          <p class="note">{t.wingAirfoilHint}</p>
        </section>

        <section>
          <h3>{t.wingAnalysis}</h3>
          <label class="field">
            <span>{t.method}</span>
            <select value={method} onChange={(e) => setMethod(e.currentTarget.value as Method)}>
              <option value="vlm">{t.methodVlm}</option>
              <option value="vlm_visc">{t.methodVlmVisc}</option>
              <option value="llt">{t.methodLlt}</option>
            </select>
          </label>
          {method !== "vlm" && (
            <>
              <div class="grid2f">
                <label class="field">
                  <span>{t.speed} [m/s]</span>
                  <input type="number" min={1} step={1} value={speed} onInput={(e) => setSpeed(Number(e.currentTarget.value) || 20)} />
                </label>
                <label class="field">
                  <span>{t.altitude} [m]</span>
                  <input type="number" step={100} value={altitude} onInput={(e) => setAltitude(Number(e.currentTarget.value) || 0)} />
                </label>
                <label class="field">
                  <span>Ncrit</span>
                  <input type="number" step={0.5} min={0.5} max={20} value={ncrit} onInput={(e) => setNcrit(Number(e.currentTarget.value) || 9)} />
                </label>
                <label class="field">
                  <span>{t.frictionModel}</span>
                  <select value={xfoilMode ? "x" : "c"} onChange={(e) => setXfoilMode(e.currentTarget.value === "x")}>
                    <option value="c">{t.modelCalibrated}</option>
                    <option value="x">{t.modelXfoil}</option>
                  </select>
                </label>
              </div>
              <p class="note">{method === "llt" ? t.lltNote : t.vlmViscNote}</p>
            </>
          )}
          <div class="grid2f">
            <label class="field">
              <span>{t.chordPanels}</span>
              <input type="number" min={2} max={40} value={nc} onInput={(e) => setNc(Math.round(Number(e.currentTarget.value)) || 16)} />
            </label>
            <label class="field">
              <span>{t.spanPanels}</span>
              <input type="number" min={2} max={60} value={nHalf} onInput={(e) => setNHalf(Math.round(Number(e.currentTarget.value)) || 20)} />
            </label>
          </div>
          <div class="row3">
            <label class="field">
              <span>α {t.from}</span>
              <input type="number" value={aFrom} onInput={(e) => setAFrom(Number(e.currentTarget.value))} />
            </label>
            <label class="field">
              <span>α {t.to}</span>
              <input type="number" value={aTo} onInput={(e) => setATo(Number(e.currentTarget.value))} />
            </label>
            <label class="field">
              <span>{t.step}</span>
              <input type="number" min={0.25} step={0.25} value={aStep} onInput={(e) => setAStep(Number(e.currentTarget.value))} />
            </label>
          </div>
          <label class="field">
            <span>{t.spanAlpha}</span>
            <input type="number" step={0.5} value={spanAlpha} onInput={(e) => setSpanAlpha(Number(e.currentTarget.value))} />
          </label>
          {method === "vlm" && <p class="note">{t.vlmNote}</p>}
        </section>

        {res && (
          <section>
            <h3>{t.wingReference}</h3>
            <dl class="readout">
              <dt>{t.area}</dt>
              <dd>{num(res.reference.area, 4)} m²</dd>
              <dt>{t.span}</dt>
              <dd>{num(res.reference.span, 3)} m</dd>
              <dt>{t.aspectRatio}</dt>
              <dd>{num(res.reference.aspectRatio, 2)}</dd>
              <dt>MAC</dt>
              <dd>{num(res.reference.mac, 4)} m</dd>
              <dt>{t.sweepC4}</dt>
              <dd>{num(res.reference.sweepC4, 2)}°</dd>
              <dt>{t.panelCount}</dt>
              <dd>{res.panels}</dd>
            </dl>
          </section>
        )}
      </aside>

      <div class="plots">
        {error && <p class="error">{error}</p>}
        {busy && <p class="note">{method === "vlm" ? t.computing : t.computingPolars}</p>}
        <Plot title={t.planform} height={240} equalAspect xLabel="y [m]" yLabel="−x [m]" series={planform} />
        {res && (
          <>
            <View3D pts={res.mesh.pts} nc={res.mesh.nc} ns={res.mesh.ns} values={res.dcp} height={300} label={`${t.view3d}: ΔCp, α = ${num(res.span.alpha, 1)}°`} resetLabel={t.resetView} />
            {cur && (
              <dl class="readout big four">
                <dt>CL</dt>
                <dd>{num(cur.cl, 4)}</dd>
                <dt>{viscousRes ? "CD" : "CDi"}</dt>
                <dd>{num(viscousRes ? cur.cd ?? cur.cdi : cur.cdi, 5)}</dd>
                <dt>Cm</dt>
                <dd>{num(cur.cm, 4)}</dd>
                <dt>{viscousRes ? "L/D" : "e"}</dt>
                <dd>{viscousRes ? num(cur.cl / (cur.cd ?? cur.cdi), 1) : cur.e == null ? "—" : num(cur.e, 3)}</dd>
              </dl>
            )}
            {viscousRes && cur && (
              <p class="note">
                CDi {num(cur.cdi, 5)}, {t.profileDrag} {num(cur.cdv ?? 0, 5)}
                {cur.e != null && <>, e {num(cur.e, 3)}</>}
                {summary && (
                  <>
                    {/* VLM doğrusal: CL max anlamsız; yalnız LLT'de */}
                    {res.method === "llt" && (
                      <>
                        {" · "}CL max {num(summary.clMax, 3)} ({num(summary.alphaClMax, 1)}°)
                        {summary.atEnd && <span class="warn" title={t.stallNotReached}> *</span>}
                      </>
                    )}
                    {summary.firstStall != null && <>{" · "}{t.stallOnset} {num(summary.firstStall, 1)}°</>}
                  </>
                )}
              </p>
            )}
            {res.points.some((p) => !p.converged) && <p class="error">{t.wingNotConverged(res.points.filter((p) => !p.converged).map((p) => p.alpha).join(", "))}</p>}
            {summary?.atEnd && res.method === "llt" && <p class="note">* {t.stallNotReached}</p>}
            {res.points.some((p) => p.clipped) && <p class="note">{t.polarRangeWarning}</p>}
            {res.polars.length > 0 && (
              <p class="note">
                {t.polarsUsed}:{" "}
                {Array.from(new Map(res.polars.map((p) => [p.airfoil, p])).values())
                  .map((p) => `${p.airfoil.replace(/^(naca|lib):/, "")} @ Re ${p.re.map((r) => (r / 1e5).toFixed(1)).join("/")}·10⁵ (Cl max ${p.clMax.map((c) => c.toFixed(2)).join("/")})`)
                  .join("; ")}
                {res.mach > 0.1 && `, M = ${num(res.mach, 2)}`}
              </p>
            )}
            <Plot title={`${t.spanLoad}, α = ${num(res.span.alpha, 1)}°`} height={260} xLabel="y [m]" yLabel="cl" series={spanSeries} />
            <div class="grid2">
              <Plot title="CL – α" height={240} xLabel="α [°]" yLabel="CL" series={[{ x: pts.map((p) => p.alpha), y: pts.map((p) => p.cl), color: col, markers: true }]} />
              <Plot
                title={viscousRes ? "CL – CD" : "CL – CDi"}
                height={240}
                xLabel={viscousRes ? "CD" : "CDi"}
                yLabel="CL"
                series={[{ x: pts.map((p) => (viscousRes ? p.cd ?? p.cdi : p.cdi)), y: pts.map((p) => p.cl), color: col, markers: true }]}
              />
              <Plot title="Cm – α" height={240} xLabel="α [°]" yLabel="Cm" series={[{ x: pts.map((p) => p.alpha), y: pts.map((p) => p.cm), color: col, markers: true }]} />
              {viscousRes ? (
                <Plot title="L/D – α" height={240} xLabel="α [°]" yLabel="L/D" series={[{ x: pts.map((p) => p.alpha), y: pts.map((p) => p.cl / (p.cd ?? p.cdi)), color: col, markers: true }]} />
              ) : (
              <Plot title="e – α" height={240} xLabel="α [°]" yLabel="e" series={[{ x: pts.filter((p) => p.e != null && Math.abs(p.cl) > 0.05).map((p) => p.alpha), y: pts.filter((p) => p.e != null && Math.abs(p.cl) > 0.05).map((p) => p.e as number), color: col, markers: true }]} />
              )}
            </div>
          </>
        )}
      </div>
    </div>
  );
}
