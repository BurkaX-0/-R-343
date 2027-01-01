// Kanat çalışma alanı: bölüm tablosu, planform ve 3D görünüm, VLM sonuçları.
import { DEFAULT_FUSE, DEFAULT_HT, DEFAULT_VT, scaleTail } from "./tail";
import { useSummary } from "./summary";
import { Bands, SolveError } from "./notice";
import { useEffect, useState } from "preact/hooks";
import { useDocVersion, useField } from "./project";
import { Num, NumV, parseNum, Quantity, useQ } from "./unitsys";
import { badInput, useSolve } from "./useSolve";
import { saveText } from "./files";
import { Plot, Series } from "./plot";
import { View3D } from "./view3d";
import { Strings } from "./i18n";

/** Hesap null (sonsuz ya da tanımsız) döndürürse sayfa çökmesin */
export const num = (v: number | null | undefined, d: number) => (v == null || !Number.isFinite(v) ? "—" : v.toFixed(d).replace("-", "\u2212"));
/** α aralığı; boş, ters ya da aşırı uzun aralık sessizce kırpılmaz */
export function alphaList(from: number, to: number, step: number, limit: number): number[] {
  const n = Math.floor((to - from) / step + 1e-9) + 1;
  if (!(step > 0) || !(n >= 1) || n > limit) throw badInput("angleRange");
  return Array.from({ length: n }, (_, i) => Math.round((from + i * step) * 1000) / 1000);
}

export interface Row {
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
  cy?: number;
  cRoll?: number;
  cn?: number;
  xcp?: number | null;
  speed?: number | null;
}

interface WingResult {
  reference: { area: number; span: number; mac: number; macXle: number; macY: number; aspectRatio: number; sweepC4: number };
  xRef: number;
  panels: number;
  mesh: { nc: number; ns: number; pts: number[][] };
  points: WingPoint[];
  span: { alpha: number; y: number[]; cl: number[]; clc: number[]; ai: number[]; cd?: number[]; clMax?: number[]; stalled?: boolean[]; bending?: number[]; re?: number[] };
  warnings: string[];
  rho: number;
  method: Method;
  mach: number;
  polars: { airfoil: string; re: number[]; clMax: number[] }[];
  dcp: number[];
}

export const DEFAULT_ROWS: Row[] = [
  { y: "0", chord: "0.30", offset: "0", dihedral: "3", twist: "0", airfoil: "2412" },
  { y: "0.6", chord: "0.26", offset: "0.02", dihedral: "3", twist: "-1", airfoil: "2412" },
  { y: "1.0", chord: "0.16", offset: "0.08", dihedral: "3", twist: "-2", airfoil: "2412" },
];

/** "2412" ya da "NACA 2412" → NACA, başka metin → kütüphane kimliği, boş → düz levha */
export const airfoilSpec = (s: string) => {
  const v = s.trim().replace(/^naca[\s-]*(?=\d{4,5}$)/i, "");
  if (!v) return "";
  return /^\d{4,5}$/.test(v) ? `naca:${v}` : `lib:${v}`;
};

export function WingWorkspace({ t, active, rows, setRows }: { t: Strings; active: boolean; rows: Row[]; setRows: (v: Row[] | ((r: Row[]) => Row[])) => void }) {
  const [nc, setNc] = useField("wing.nc", 16);
  const [nHalf, setNHalf] = useField("wing.nHalf", 20);
  const [aFrom, setAFrom] = useField("wing.aFrom", -4);
  const [aTo, setATo] = useField("wing.aTo", 12);
  const [aStep, setAStep] = useField("wing.aStep", 2);
  const [spanAlpha, setSpanAlpha] = useField("wing.spanAlpha", 4);
  const [method, setMethod] = useField<Method>("wing.method", "vlm");
  const [speed, setSpeed] = useField("wing.speed", 20);
  const [altitude, setAltitude] = useField("wing.altitude", 0);
  const [ncrit, setNcrit] = useField("wing.ncrit", 9);
  const [xfoilMode, setXfoilMode] = useField("wing.xfoilMode", false);
  const [beta, setBeta] = useField("wing.beta", 0);
  const [groundOn, setGroundOn] = useField("wing.groundOn", false);
  const [groundH, setGroundH] = useField("wing.groundH", 0.3);
  const [massText, setMassText] = useField("wing.massText", "");
  const [xRefText, setXRefText] = useField("wing.xRefText", "");
  const [showWizard, setShowWizard] = useState(false);
  const [wiz, setWiz] = useField("wing.wiz", { span: "2", root: "0.30", taper: "0.6", sweep: "0", dihedral: "3", twist: "-2", rootFoil: "2412", tipFoil: "2412" });
  const [withTail, setWithTail] = useField("wing.wizTail", true);
  const [ht, setHt] = useField("plane.ht", DEFAULT_HT);
  const [vt, setVt] = useField("plane.vt", DEFAULT_VT);
  const [fuse, setFuse] = useField("plane.fuse", DEFAULT_FUSE);
  const [formError, setFormError] = useState<"wizardInvalid" | "wingFileInvalid" | null>(null);
  const ver = useDocVersion();
  useEffect(() => setFormError(null), [ver]);
  const q = useQ();
  const L = (v: number) => q.v("len", v);
  const m = q.u("len");

  const cellName = { y: "y", chord: t.chord, offset: t.offsetLe, dihedral: t.dihedral, twist: t.twist };
  const setCell = (i: number, k: keyof Row, v: string) => setRows((rs) => rs.map((r, j) => (j === i ? { ...r, [k]: v } : r)));
  const addRow = () =>
    setRows((rs) => {
      const last = rs[rs.length - 1];
      const prev = rs[rs.length - 2] ?? last;
      const dy = parseNum(last.y) - parseNum(prev.y) || 0.5;
      return [...rs, { ...last, y: String(+(parseNum(last.y) + dy).toFixed(4)) }];
    });
  const removeRow = (i: number) => setRows((rs) => (rs.length > 2 ? rs.filter((_, j) => j !== i) : rs));

  const { res, error, stale, busy } = useSolve<WingResult>(
    t,
    "wing_solve",
    () => {
      const sections = rows.map((r) => ({
        y: parseNum(r.y),
        chord: parseNum(r.chord),
        offset: parseNum(r.offset),
        dihedral: parseNum(r.dihedral),
        twist: parseNum(r.twist),
        airfoil: airfoilSpec(r.airfoil),
      }));
      if (sections.some((s) => [s.y, s.chord, s.offset, s.dihedral, s.twist].some((v) => !Number.isFinite(v)))) throw badInput("wingInvalidNumber");
      const opt = (s: string) => {
        if (s.trim() === "") return undefined;
        const v = parseNum(s);
        if (!Number.isFinite(v)) throw badInput("invalidNumbers");
        return v;
      };
      const mass = opt(massText);
      if (mass != null && !(mass > 0)) throw badInput("invalidNumbers");
      return {
        sections, nc, nHalf, spanAlpha, method, speed, altitude, ncrit, xfoilMode, beta,
        alphas: alphaList(aFrom, aTo, aStep, 60),
        groundHeight: groundOn ? groundH : undefined,
        mass,
        xRef: opt(xRefText),
      };
    },
    [rows, nc, nHalf, aFrom, aTo, aStep, spanAlpha, method, speed, altitude, ncrit, xfoilMode, beta, groundOn, groundH, massText, xRefText],
    active,
  );

  // ---- planform sihirbazı: çeyrek veter ok açısından hücum kenarı kaçıklığı ----
  const applyWizard = () => {
    const b = parseNum(wiz.span), cr = parseNum(wiz.root), lam = parseNum(wiz.taper), sw = parseNum(wiz.sweep);
    const dih = parseNum(wiz.dihedral), tw = parseNum(wiz.twist);
    if (![b, cr, lam, sw, dih, tw].every(Number.isFinite) || b <= 0 || cr <= 0 || lam < 0 || lam > 3) {
      setFormError("wizardInvalid");
      return;
    }
    const semi = b / 2, ct = cr * lam;
    const off = 0.25 * cr + semi * Math.tan((sw * Math.PI) / 180) - 0.25 * ct;
    const f = (v: number) => String(+v.toFixed(5));
    const next: Row[] = [
      { y: "0", chord: f(cr), offset: "0", dihedral: f(dih), twist: "0", airfoil: wiz.rootFoil },
      { y: f(semi), chord: f(ct), offset: f(off), dihedral: f(dih), twist: f(tw), airfoil: wiz.tipFoil },
    ];
    const rest = withTail && scaleTail(rows, next, ht, vt, fuse);
    if (rest) {
      setHt(rest.ht);
      setVt(rest.vt);
      setFuse(rest.fuse);
    }
    setRows(next);
    setShowWizard(false);
  };

  // ---- dışa aktarma / kaydetme ----
  const download = (text: string, name: string, type = "text/plain") => void saveText(text, name, type);
  const exportCsv = () => {
    if (!res) return;
    const head = ["alpha", "CL", "CDi", "CDv", "CD", "Cm", "e", "CY", "Cl_roll", "Cn", "x_cp_m", "V_level_m/s", "converged", "stalled_stations"];
    const lines = [head.join(",")];
    for (const p of res.points)
      lines.push([p.alpha, p.cl, p.cdi, p.cdv ?? "", p.cd ?? "", p.cm, p.e ?? "", p.cy ?? "", p.cRoll ?? "", p.cn ?? "", p.xcp ?? "", p.speed ?? "", p.converged, p.stalled ?? ""].join(","));
    lines.push("", `span_alpha,${res.span.alpha}`, "y_m,cl,cl_c_over_mac,alpha_i_deg,cd,cl_max,stalled,bending_coef");
    res.span.y.forEach((y, k) =>
      lines.push([y, res.span.cl[k], res.span.clc[k], res.span.ai[k], res.span.cd?.[k] ?? "", res.span.clMax?.[k] ?? "", res.span.stalled?.[k] ?? "", res.span.bending?.[k] ?? ""].join(",")),
    );
    download(lines.join("\n"), "wing.csv", "text/csv");
  };
  const saveWing = () =>
    download(
      JSON.stringify({ format: "GR-343 wing", version: 1, rows, nc, nHalf, method, speed, altitude, ncrit, xfoilMode, beta, groundOn, groundH, mass: massText, xRef: xRefText, alpha: { from: aFrom, to: aTo, step: aStep, span: spanAlpha } }, null, 2),
      "wing.gr343.json",
      "application/json",
    );
  const loadWing = async (e: Event) => {
    const input = e.currentTarget as HTMLInputElement;
    const f = input.files?.[0];
    if (!f) return;
    try {
      const d = JSON.parse(await f.text());
      if (d.format !== "GR-343 wing" || !Array.isArray(d.rows) || d.rows.length < 2) throw new Error();
      setRows(d.rows);
      if (d.nc) setNc(d.nc);
      if (d.nHalf) setNHalf(d.nHalf);
      if (d.method) setMethod(d.method);
      if (d.speed) setSpeed(d.speed);
      if (d.altitude != null) setAltitude(d.altitude);
      if (d.ncrit) setNcrit(d.ncrit);
      setXfoilMode(!!d.xfoilMode);
      setBeta(d.beta ?? 0);
      setGroundOn(!!d.groundOn);
      if (d.groundH) setGroundH(d.groundH);
      setMassText(d.mass ?? "");
      setXRefText(d.xRef ?? "");
      if (d.alpha) (setAFrom(d.alpha.from), setATo(d.alpha.to), setAStep(d.alpha.step), setSpanAlpha(d.alpha.span));
      setFormError(null);
    } catch {
      setFormError("wingFileInvalid");
    }
    input.value = "";
  };

  // ---- planform (üstten): hücum ve firar kenarı, iki yarı ----
  const planform: Series[] = [];
  const secs = rows.map((r) => ({ y: parseNum(r.y), c: parseNum(r.chord), o: parseNum(r.offset) }));
  if (secs.every((s) => Number.isFinite(s.y + s.c + s.o))) {
    const half = (sg: number) => {
      const xs = [...secs.map((s) => s.o), ...secs.slice().reverse().map((s) => s.o + s.c), secs[0].o];
      const ys = [...secs.map((s) => sg * s.y), ...secs.slice().reverse().map((s) => sg * s.y), 0];
      return { x: ys.map(L), y: xs.map((x) => -L(x)), color: "var(--ink)", width: 1.3 } as Series;
    };
    planform.push(half(1), half(-1));
    for (const s of secs) {
      planform.push({ x: [L(s.y), L(s.y)], y: [-L(s.o), -L(s.o + s.c)], color: "var(--ink-2)", width: 0.8, dash: "3 3" });
      planform.push({ x: [-L(s.y), -L(s.y)], y: [-L(s.o), -L(s.o + s.c)], color: "var(--ink-2)", width: 0.8, dash: "3 3" });
    }
    if (res) {
      const r = res.reference;
      planform.push({ x: [L(r.macY), L(r.macY)], y: [-L(r.macXle), -L(r.macXle + r.mac)], color: "var(--test)", width: 2, label: "MAC" });
      planform.push({ x: [0], y: [-L(res.xRef)], color: "var(--test)", markers: true, noLine: true, label: t.momentRef });
    }
  }

  // ---- sonuç grafikleri ----
  const pts = res?.points ?? [];
  const col = "var(--data)";
  const spanSeries: Series[] = [];
  if (res) {
    const r = res.reference;
    const cur = res.points.find((p) => Math.abs(p.alpha - res.span.alpha) < 1e-9);
    spanSeries.push({ x: res.span.y.map(L), y: res.span.cl, color: col, width: 1.6, label: t.localCl });
    spanSeries.push({ x: res.span.y.map(L), y: res.span.clc, color: "var(--ink)", width: 1.2, dash: "5 3", label: "cl·c / MAC" });
    if (res.span.clMax) {
      spanSeries.push({ x: res.span.y.map(L), y: res.span.clMax, color: "var(--test)", width: 1.2, dash: "6 3", label: t.localClMax });
      const st = res.span.stalled ?? [];
      const sy = res.span.y.filter((_, k) => st[k]);
      if (sy.length) spanSeries.push({ x: sy.map(L), y: res.span.cl.filter((_, k) => st[k]), color: "var(--test)", markers: true, noLine: true, label: t.stalledStations });
    }
    if (cur) {
      // Aynı CL'deki eliptik dağılım: cl·c/MAC = 4·S·CL/(π·b·MAC)·√(1−(2y/b)²)
      const ys = Array.from({ length: 81 }, (_, k) => -r.span / 2 + (r.span * k) / 80);
      const k0 = (4 * r.area * cur.cl) / (Math.PI * r.span * r.mac);
      spanSeries.push({ x: ys.map(L), y: ys.map((y) => k0 * Math.sqrt(Math.max(0, 1 - (2 * y / r.span) ** 2))), color: "var(--ink-2)", width: 1, dash: "1 3", label: t.ellipticRef });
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

  useSummary("navWing", active, !busy && (res != null || error != null), error || !res ? t.sumError : `${q.f("len", res.reference.span, 2)}, AR ${num(res.reference.aspectRatio, 1)}`, error != null, ver);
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
                <col style={{ width: "16%" }} />
                <col style={{ width: "12%" }} />
                <col style={{ width: "16%" }} />
                <col style={{ width: "23%" }} />
                <col style={{ width: "6%" }} />
              </colgroup>
              <thead>
                <tr>
                  <th>y [{m}]</th>
                  <th>{t.chord} [{m}]</th>
                  <th title={t.tipLeOffset}>{t.offsetLe} [{m}]</th>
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
                        {k === "airfoil" ? (
                          <input aria-label={`${t.airfoil} ${i + 1}`} value={r[k]} onInput={(e) => setCell(i, k, e.currentTarget.value)} />
                        ) : (
                          <Num bare ariaLabel={`${cellName[k]} ${i + 1}`} q={k === "dihedral" || k === "twist" ? undefined : "len"} value={r[k]} disabled={k === "y" && i === 0} set={(v) => setCell(i, k, v)} />
                        )}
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
          <div class="btnrow">
            <button class="plain" onClick={addRow}>
              {t.addSection}
            </button>
            <button class="plain" onClick={() => setShowWizard((v) => !v)} aria-expanded={showWizard}>
              {t.planformWizard}
            </button>
          </div>
          <div class="btnrow">
            <button class="plain" onClick={saveWing}>
              {t.saveWing}
            </button>
            <label class="plain filebtn">
              {t.openWing}
              <input type="file" accept=".json" onChange={loadWing} />
            </label>
          </div>
          {showWizard && (
            <div class="subpanel">
              <div class="grid2f">
                {(
                  [
                    ["span", t.span, "len"],
                    ["root", t.rootChord, "len"],
                    ["taper", t.taperRatio],
                    ["sweep", `${t.sweepC4} [°]`],
                    ["dihedral", `${t.dihedral} [°]`],
                    ["twist", `${t.tipTwist} [°]`],
                  ] as [keyof typeof wiz, string, Quantity | undefined][]
                ).map(([k, label, qty]) => (
                  <Num key={k} label={label} q={qty} value={wiz[k]} set={(v) => setWiz({ ...wiz, [k]: v })} />
                ))}
                {(["rootFoil", "tipFoil"] as const).map((k) => (
                  <label class="field" key={k}>
                    <span>{k === "rootFoil" ? t.rootAirfoil : t.tipAirfoil}</span>
                    <input value={wiz[k]} onInput={(e) => setWiz({ ...wiz, [k]: e.currentTarget.value })} />
                  </label>
                ))}
              </div>
              <label class="check">
                <input type="checkbox" checked={withTail} onChange={(e) => setWithTail(e.currentTarget.checked)} />
                {t.wizardTail}
              </label>
              <button class="primary" onClick={applyWizard}>
                {t.applyWizard}
              </button>
              {formError === "wizardInvalid" && <p class="error">{t.wizardInvalid}</p>}
              <p class="note">{t.wizardNote}</p>
            </div>
          )}
          {formError === "wingFileInvalid" && <p class="error">{t.wingFileInvalid}</p>}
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
                <NumV label={t.speed} q="speed" min={1} max={300} step={1} value={speed} set={setSpeed} />
                <NumV label={t.altitude} q="alt" step={100} value={altitude} set={setAltitude} />
                <NumV label="Ncrit" step={0.5} min={0.5} max={20} value={ncrit} set={setNcrit} />
                <label class="field full">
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
            <NumV label={t.chordPanels} integer step={1} min={2} max={40} value={nc} set={setNc} />
            <NumV label={t.spanPanels} integer step={1} min={2} max={60} value={nHalf} set={setNHalf} />
          </div>
          <div class="row3">
            <NumV label={`α ${t.from}`} step={1} min={-90} max={90} value={aFrom} set={setAFrom} />
            <NumV label={`α ${t.to}`} step={1} min={-90} max={90} value={aTo} set={setATo} />
            <NumV label={t.step} step={0.25} min={0.1} max={30} value={aStep} set={setAStep} />
          </div>
          <NumV label={t.spanAlpha} step={0.5} min={-90} max={90} value={spanAlpha} set={setSpanAlpha} />
          {method === "vlm" && <p class="note">{t.vlmNote}</p>}
          <div class="grid2f">
            <NumV label={`${t.sideslip} β [°]`} step={1} min={-30} max={30} value={beta} set={setBeta} />
            <Num label={t.mass} q="mass" ok={(v) => v > 0} optional placeholder={t.optional} value={massText} set={setMassText} />
            <Num label={t.cgX} q="len" optional placeholder={res && !xRefText ? num(L(res.xRef), m === "m" ? 4 : 2) : t.auto} value={xRefText} set={setXRefText} />
            {method === "vlm" && (
              <NumV label={t.altitude} q="alt" step={100} value={altitude} set={setAltitude} />
            )}
          </div>
          <label class="check">
            <input type="checkbox" checked={groundOn} onChange={(e) => setGroundOn(e.currentTarget.checked)} />
            {t.groundEffect}
          </label>
          {groundOn && (
            <NumV label={t.groundHeight} q="len" step={0.05} min={0.01} max={1000} value={groundH} set={setGroundH} />
          )}
          {res?.warnings.includes("polar_missing") && <p class="error">{t.polarMissing}</p>}
          {res?.warnings.includes("llt_ignores_beta_ground") && <p class="error">{t.lltIgnoresBeta}</p>}
        </section>

        {res && (
          <section>
            <h3>{t.wingReference}</h3>
            <dl class="readout">
              <dt>{t.area}</dt>
              <dd>{q.f("area", res.reference.area, q.u("area") === "m²" ? 4 : 2)}</dd>
              <dt>{t.span}</dt>
              <dd>{q.f("len", res.reference.span, m === "m" ? 3 : 1)}</dd>
              <dt>{t.aspectRatio}</dt>
              <dd>{num(res.reference.aspectRatio, 2)}</dd>
              <dt>MAC</dt>
              <dd>{q.f("len", res.reference.mac, m === "m" ? 4 : 2)}</dd>
              <dt>{t.sweepC4}</dt>
              <dd>{num(res.reference.sweepC4, 2)}°</dd>
              <dt>{t.panelCount}</dt>
              <dd>{res.panels}</dd>
            </dl>
          </section>
        )}
      </aside>

      <div class={stale ? "plots stale" : "plots"}>
        {error && (
          <SolveError t={t} error={error} stale={stale} />
        )}
        {busy && <p class="note">{method === "vlm" ? t.computing : t.computingPolars}</p>}
        <div class="pair">
          <Plot title={t.planform} height={240} equalAspect xLabel={`y [${m}]`} yLabel={`−x [${m}]`} series={planform} />
          {res && <View3D pts={res.mesh.pts} nc={res.mesh.nc} ns={res.mesh.ns} values={res.dcp} height={300} label={`${t.view3d}: ΔCp, α = ${num(res.span.alpha, 1)}°`} resetLabel={t.resetView} />}
        </div>
        {res && (
          <>
            {cur && (
              <dl class="readout big four">
                <dt>CL</dt>
                <dd>{num(cur.cl, 4)}</dd>
                <dt>{viscousRes ? "CD" : "CDi"}</dt>
                <dd>{num(viscousRes ? cur.cd ?? cur.cdi : cur.cdi, 5)}</dd>
                <dt>Cm</dt>
                <dd>{num(cur.cm, 4)}</dd>
                <dt title={!viscousRes && res.warnings && groundOn && method !== "llt" ? t.effectiveENote : undefined}>{viscousRes ? "L/D" : groundOn && method !== "llt" ? t.effectiveE : "e"}</dt>
                <dd>{viscousRes ? num(cur.cl / (cur.cd ?? cur.cdi), 1) : cur.e == null ? "—" : num(cur.e, 3)}</dd>
              </dl>
            )}
            <Bands t={t} items={viscousRes ? [t.bandSlope, t.bandClMax, t.bandLd] : [t.bandSlope, t.bandInviscid]} />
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
            {groundOn && method !== "llt" && <p class="note">{t.effectiveENote}</p>}
            {cur && (
              <p class="note">
                {cur.xcp != null && <>{t.centerOfPressure} x = {q.f("len", cur.xcp, m === "m" ? 4 : 2)}</>}
                {cur.speed != null && <>{" · "}{t.levelSpeed} {q.f("speed", cur.speed, 1)}</>}
                {beta !== 0 && cur.cy != null && (
                  <>
                    {" · "}CY {num(cur.cy, 5)}, Cl {num(cur.cRoll ?? 0, 5)}, Cn {num(cur.cn ?? 0, 5)}
                  </>
                )}
              </p>
            )}
            <div class="btnrow">
              <button class="plain" onClick={exportCsv}>
                {t.exportTable}
              </button>
            </div>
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
            <div class="pair">
              <Plot title={`${t.spanLoad}, α = ${num(res.span.alpha, 1)}°`} height={260} xLabel={`y [${m}]`} yLabel="cl" series={spanSeries} />
              {res.span.bending && (
                <Plot
                  title={`${t.bendingMoment}, α = ${num(res.span.alpha, 1)}°`}
                  height={200}
                  xLabel={`y [${m}]`}
                  yLabel="M / (q·S·b)"
                  series={[{ x: res.span.y.map(L), y: res.span.bending, color: col, width: 1.5 }]}
                />
              )}
              {res.span.re && res.span.re.length === res.span.y.length && (
                <Plot title={t.localRe} height={200} xLabel={`y [${m}]`} yLabel="Re" series={[{ x: res.span.y.map(L), y: res.span.re, color: col, width: 1.5 }]} />
              )}
              {pts.some((p) => p.speed != null) && (
                <Plot title={t.levelSpeedPlot} height={220} xLabel="α [°]" yLabel={`V [${q.u("speed")}]`} series={[{ x: pts.filter((p) => p.speed != null).map((p) => p.alpha), y: pts.filter((p) => p.speed != null).map((p) => q.v("speed", p.speed as number)), color: col, markers: true }]} />
              )}
            </div>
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
