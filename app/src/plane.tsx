// Uçak çalışma alanı: kanat + yatay kuyruk + dikey kuyruk tek VLM'de,
// denge (trim), nötr nokta, statik pay ve yanal-yönsel türevler.
import { useSummary } from "./summary";
import { Bands, SolveError } from "./notice";
import { useEffect, useState } from "preact/hooks";
import { fieldValue, useDocVersion, useField } from "./project";
import { Num, NumV, parseNum, Quantity, useQ } from "./unitsys";
import { badInput, useSolve } from "./useSolve";
import { saveText } from "./files";
import { Plot, Series } from "./plot";
import { View3D } from "./view3d";
import { ColorBar, PALETTES, ramp } from "./flow";
import { Strings } from "./i18n";
import { airfoilSpec, alphaList, DEFAULT_ROWS, num, Row } from "./wing";

interface Tail {
  on: boolean;
  /** yatay kuyrukta tam açıklık, dikey kuyrukta yükseklik [m] */
  span: string;
  root: string;
  tip: string;
  /** uç hücum kenarının kökten geriye kaçıklığı [m] */
  sweep: string;
  x: string;
  z: string;
  incidence: string;
  /** yalnız yatay kuyruk; V-kuyruk için büyük değer */
  dihedral: string;
  airfoil: string;
}

type CtlKind = "elevator" | "aileron" | "rudder";
interface Ctl {
  on: boolean;
  hinge: string;
  eta0: string;
  eta1: string;
  deflection: string;
}
const DEFAULT_CTL: Record<CtlKind, Ctl> = {
  elevator: { on: true, hinge: "0.70", eta0: "0", eta1: "1", deflection: "0" },
  aileron: { on: true, hinge: "0.75", eta0: "0.5", eta1: "0.95", deflection: "0" },
  rudder: { on: true, hinge: "0.60", eta0: "0", eta1: "1", deflection: "0" },
};

interface Mode {
  name: "short_period" | "phugoid" | "dutch_roll" | "roll" | "spiral" | "roll_spiral" | "aperiodic";
  re: number;
  im: number;
  freq: number | null;
  zeta: number | null;
  tHalf: number | null;
}

interface PlanePoint {
  cdv: number | null;
  cd: number | null;
  stalled: number;
  alpha: number;
  cl: number;
  cdi: number;
  cm: number;
  cy: number;
  cRoll: number;
  cn: number;
  e: number | null;
  surfCl: number[];
  speed: number | null;
}

export interface PlaneResult {
  reference: { area: number; span: number; mac: number; macXLe: number; macY: number; aspectRatio: number };
  xRef: number;
  panels: number;
  beta: number;
  surfaces: { name: string; fin: boolean }[];
  points: PlanePoint[];
  stability: { clAlpha: number; cmAlpha: number; xNp: number; staticMargin: number; cyBeta: number; clBeta: number; cnBeta: number };
  trim: { alpha: number; cl: number; cdi: number; speed: number | null } | null;
  fuselage: { cda: number; cd: number; wetted: number; formFactor: number; cmAlpha: number; cnBeta: number } | null;
  clMax: { alpha: number; cl: number } | null;
  level: { speed: number; alpha: number; elevator: number; cl: number; cdi: number; cdv: number | null; ld: number; drag: number; power: number } | null;
  dynamics: { speed: number; alpha: number; inertiaEstimated: boolean; inertia: { ixx: number; iyy: number; izz: number; ixz: number }; longitudinal: Mode[]; lateral: Mode[]; derivatives: Record<"clQ" | "cmQ" | "cyP" | "clP" | "cnP" | "cyR" | "clR" | "cnR", number> } | null;
  controls: { kind: CtlKind; cl: number; cm: number; cy: number; cRoll: number; cn: number }[];
  view: { alpha: number; quads: { p: number[][]; dcp: number }[]; lines: number[][][]; heat: number[] };
  warnings: string[];
}

const DEFAULT_HT: Tail = { on: true, span: "0.60", root: "0.16", tip: "0.11", sweep: "0.03", x: "0.95", z: "0.05", incidence: "-1", dihedral: "0", airfoil: "0009" };
const DEFAULT_VT: Tail = { on: true, span: "0.22", root: "0.18", tip: "0.10", sweep: "0.08", x: "0.93", z: "0.05", incidence: "0", dihedral: "0", airfoil: "0009" };
const SURF_COLORS = ["var(--data)", "var(--test)", "var(--ink-2)"];

const DEFAULT_FUSE = { on: true, length: "1.1", width: "0.10", height: "0.12", roundness: "round" };
const DEFAULT_VIEW = { color: "dcp", alpha: "4", lines: true };
const DEFAULT_EXTRA = { cda: "0", interference: "5" };

const tailSections = (s: Tail, fin: boolean) => {
  const [span, root, tip, sweep] = [s.span, s.root, s.tip, s.sweep].map(parseNum);
  const a = airfoilSpec(s.airfoil);
  const dihedral = fin ? 0 : parseNum(s.dihedral);
  return [
    { y: 0, chord: root, offset: 0, dihedral, twist: 0, airfoil: a },
    { y: fin ? span : span / 2, chord: tip, offset: sweep, dihedral, twist: 0, airfoil: a },
  ];
};

/** Projedeki alanlardan plane_solve girdisi. Performans ve görev sekmeleri de
 *  uçağı bununla çözer. Geçersiz sayı varsa hata fırlatır. */
export function planeRequest(): Record<string, unknown> {
  const F = <T,>(k: string, d: T) => fieldValue<T>(`plane.${k}`, d);
  const need = (s: string, key: keyof Strings) => {
    const v = parseNum(s);
    if (!Number.isFinite(v)) throw badInput(key);
    return v;
  };
  const w = (s: string) => need(s, "wingInvalidNumber");
  const c = (s: string) => need(s, "invalidNumbers");
  const [ht, vt, ctl, inertia] = [F("ht", DEFAULT_HT), F("vt", DEFAULT_VT), F("ctl", DEFAULT_CTL), F("inertia", { ixx: "", iyy: "", izz: "", ixz: "" })];
  const [fuse, extra] = [F("fuse", DEFAULT_FUSE), F("extra", DEFAULT_EXTRA)];
  const wing = fieldValue<Row[]>("wing.rows", DEFAULT_ROWS).map((r) => ({ y: w(r.y), chord: w(r.chord), offset: w(r.offset), dihedral: w(r.dihedral), twist: w(r.twist), airfoil: airfoilSpec(r.airfoil) }));
  const surfaces: object[] = [{ name: "wing", kind: "wing", sections: wing, x: 0, z: 0, incidence: c(F("wingInc", "2")) }];
  for (const [s, fin] of [[ht, false], [vt, true]] as [Tail, boolean][]) {
    if (!s.on) continue;
    for (const v of [s.span, s.root, s.tip, s.sweep, ...(fin ? [] : [s.dihedral])]) c(v);
    surfaces.push({ name: fin ? "fin" : "htail", kind: fin ? "fin" : "htail", sections: tailSections(s, fin), x: c(s.x), z: c(s.z), incidence: fin ? 0 : c(s.incidence) });
  }
  const alphas = alphaList(F("aFrom", -4), F("aTo", 10), F("aStep", 2), 60);
  const opt = (s: string) => (s.trim() === "" ? undefined : c(s));
  const mass = opt(F("massText", "1.5"));
  if (mass != null && !(mass > 0)) throw badInput("invalidNumbers");
  // Ixx, Iyy, Izz birlikte verilirse kullanılır; yoksa kestirim
  const given = [inertia.ixx, inertia.iyy, inertia.izz].every((v) => v.trim() !== "" && parseNum(v) > 0);
  return {
    surfaces,
    alphas,
    spanAlpha: opt(F("view", DEFAULT_VIEW).alpha),
    flowLines: F("view", DEFAULT_VIEW).lines ? 16 : 0,
    beta: F("beta", 0),
    controls: (Object.keys(ctl) as CtlKind[]).filter((k) => ctl[k].on).map((k) => ({ kind: k, hinge: c(ctl[k].hinge), eta0: c(ctl[k].eta0), eta1: c(ctl[k].eta1), deflection: c(ctl[k].deflection) })),
    speed: c(F("speed", "13")),
    altitude: c(F("altitude", "0")),
    viscous: F("viscous", false),
    inertia: given ? { ixx: parseNum(inertia.ixx), iyy: parseNum(inertia.iyy), izz: parseNum(inertia.izz), ixz: parseNum(inertia.ixz || "0") || 0 } : undefined,
    fuselage: fuse.on ? { length: c(fuse.length), width: c(fuse.width), height: c(fuse.height), roundness: fuse.roundness === "round" ? 1 : fuse.roundness === "box" ? 0 : 0.5 } : undefined,
    extraCda: c(extra.cda),
    interference: c(extra.interference) / 100,
    nc: 10,
    nHalf: 16,
    mass,
    xRef: opt(F("xRefText", "")),
  };
}

export function PlaneWorkspace({ t, wingRows, onWingRows, active }: { t: Strings; wingRows: Row[]; onWingRows: (rows: Row[]) => void; active: boolean }) {
  const [wingInc, setWingInc] = useField("plane.wingInc", "2");
  const [ht, setHt] = useField<Tail>("plane.ht", DEFAULT_HT);
  const [vt, setVt] = useField<Tail>("plane.vt", DEFAULT_VT);
  const [xRefText, setXRefText] = useField("plane.xRefText", "");
  const [massText, setMassText] = useField("plane.massText", "1.5");
  const [beta, setBeta] = useField("plane.beta", 0);
  const [ctl, setCtl] = useField("plane.ctl", DEFAULT_CTL);
  const [speed, setSpeed] = useField("plane.speed", "13");
  const [altitude, setAltitude] = useField("plane.altitude", "0");
  const [viscous, setViscous] = useField("plane.viscous", false);
  const [inertia, setInertia] = useField("plane.inertia", { ixx: "", iyy: "", izz: "", ixz: "" });
  const [fuse, setFuse] = useField("plane.fuse", DEFAULT_FUSE);
  const [extra, setExtra] = useField("plane.extra", DEFAULT_EXTRA);
  const [aFrom, setAFrom] = useField("plane.aFrom", -4);
  const [aTo, setATo] = useField("plane.aTo", 10);
  const [aStep, setAStep] = useField("plane.aStep", 2);
  const [fileError, setFileError] = useState(false);
  const ver = useDocVersion();
  useEffect(() => setFileError(false), [ver]);
  const { res, error, stale, busy } = useSolve<PlaneResult>(t, "plane_solve", planeRequest, [ver], active);
  const q = useQ();
  const [view, setView] = useField("plane.view", DEFAULT_VIEW);
  const heatOn = view.color === "heat";
  // Renk ölçeği: hücum kenarı tekilliği bastırmasın diye 3–97. yüzdelik
  const cv = [...(heatOn ? (res?.view.heat ?? []) : (res?.view.quads.map((q) => q.dcp) ?? []))].sort((a, b) => a - b);
  const pct = (p: number) => cv[Math.floor(p * (cv.length - 1))] ?? 0;
  const cAbs = Math.max(Math.abs(pct(0.03)), Math.abs(pct(0.97)), 1e-3);
  const [cLo, cHi] = heatOn ? [pct(0.03), pct(0.97)] : [-cAbs, cAbs];
  const stops = heatOn ? PALETTES.heat : PALETTES.div;
  const L = (v: number) => q.v("len", v);

  const download = (text: string, name: string, type = "text/plain") => void saveText(text, name, type);
  const savePlane = () =>
    download(JSON.stringify({ format: "GR-343 aircraft", version: 1, wingRows, wingInc, ht, vt, ctl, xRef: xRefText, mass: massText, inertia, speed, altitude, viscous, beta, fuse, extra, alpha: { from: aFrom, to: aTo, step: aStep } }, null, 2), "aircraft.gr343.json", "application/json");
  const openPlane = async (e: Event) => {
    const input = e.currentTarget as HTMLInputElement;
    const f = input.files?.[0];
    if (!f) return;
    try {
      const d = JSON.parse(await f.text());
      if (d.format !== "GR-343 aircraft" || !Array.isArray(d.wingRows) || d.wingRows.length < 2) throw new Error();
      onWingRows(d.wingRows);
      setWingInc(d.wingInc ?? "0");
      setHt({ ...DEFAULT_HT, ...d.ht });
      setVt({ ...DEFAULT_VT, ...d.vt });
      setCtl({ ...DEFAULT_CTL, ...d.ctl });
      setXRefText(d.xRef ?? "");
      setMassText(d.mass ?? "");
      setInertia({ ixx: "", iyy: "", izz: "", ixz: "", ...d.inertia });
      setSpeed(d.speed ?? "13");
      setAltitude(d.altitude ?? "0");
      setViscous(!!d.viscous);
      setFuse({ ...DEFAULT_FUSE, ...d.fuse });
      setExtra({ ...DEFAULT_EXTRA, ...d.extra });
      setBeta(d.beta ?? 0);
      if (d.alpha) (setAFrom(d.alpha.from), setATo(d.alpha.to), setAStep(d.alpha.step));
      setFileError(false);
    } catch {
      setFileError(true);
    }
    input.value = "";
  };
  const exportCsv = () => {
    if (!res) return;
    const lines = ["alpha,CL,CDi,CDv,CD,Cm,CY,Cl_roll,Cn,V_level_m/s,stalled_strips"];
    for (const p of res.points) lines.push([p.alpha, p.cl, p.cdi, p.cdv ?? "", p.cd ?? "", p.cm, p.cy, p.cRoll, p.cn, p.speed ?? "", p.stalled].join(","));
    if (res.dynamics) {
      lines.push("", "mode,re_1/s,im_rad/s,freq_Hz,zeta,t_half_or_double_s");
      for (const m of [...res.dynamics.longitudinal, ...res.dynamics.lateral]) lines.push([m.name, m.re, m.im, m.freq ?? "", m.zeta ?? "", m.tHalf ?? ""].join(","));
    }
    download(lines.join("\n"), "aircraft.csv", "text/csv");
  };

  // Üstten görünüm: simetrik yüzeylerin dış hatları, dikey kuyruğun kök veteri
  const top: Series[] = [];
  {
    const outline = (secs: { y: number; chord: number; offset: number }[], x0: number, color: string) => {
      const half = secs.map((s) => [s.y, x0 + s.offset, x0 + s.offset + s.chord]);
      const ys = [...half.map((h) => h[0]), ...half.slice().reverse().map((h) => h[0])];
      const xs = [...half.map((h) => h[1]), ...half.slice().reverse().map((h) => h[2])];
      top.push({ x: [...ys, ys[0]].map(L), y: [...xs, xs[0]].map((x) => -L(x)), color, width: 1.3 });
      top.push({ x: [...ys, ys[0]].map((y) => -L(y)), y: [...xs, xs[0]].map((x) => -L(x)), color, width: 1.3 });
    };
    const wing = wingRows.map((r) => ({ y: parseNum(r.y), chord: parseNum(r.chord), offset: parseNum(r.offset) }));
    if (wing.every((s) => Number.isFinite(s.y + s.chord + s.offset))) outline(wing, 0, "var(--ink)");
    if (ht.on) {
      const s = tailSections(ht, false);
      if (s.every((q) => Number.isFinite(q.y + q.chord + q.offset))) outline(s, parseNum(ht.x), "var(--ink)");
    }
    if (vt.on) {
      const [x0, c] = [parseNum(vt.x), parseNum(vt.root)];
      if (Number.isFinite(x0 + c)) top.push({ x: [0, 0], y: [-L(x0), -L(x0 + c)], color: "var(--ink)", width: 3 });
    }
    if (res) {
      top.push({ x: [0], y: [-L(res.xRef)], color: "var(--test)", markers: true, noLine: true, label: t.cgLabel });
      top.push({ x: [0], y: [-L(res.stability.xNp)], color: "var(--data)", markers: true, noLine: true, label: t.neutralPoint });
    }
  }

  const tailEditor = (s: Tail, set: (v: Tail) => void, fin: boolean) => (
    <>
      <label class="check">
        <input type="checkbox" checked={s.on} onChange={(e) => set({ ...s, on: e.currentTarget.checked })} />
        {fin ? t.surfFin : t.surfHtail}
      </label>
      {s.on && (
        <div class="grid2f">
          {(
            [
              ["span", fin ? t.finHeight : t.span, "len"],
              ["root", t.rootChord, "len"],
              ["tip", t.tipChord, "len"],
              ["sweep", t.tipLeOffset, "len"],
              ["x", t.leX, "len"],
              ["z", t.leZ, "len"],
              ...(fin ? [] : [["incidence", `${t.incidence} [°]`], ["dihedral", `${t.dihedral} [°]`]]),
            ] as [keyof Tail, string, Quantity | undefined][]
          ).map(([k, label, qty]) => (
            <Num key={k} label={label} q={qty} value={s[k] as string} set={(v) => set({ ...s, [k]: v })} />
          ))}
          <label class="field">
            <span>{t.airfoil}</span>
            <input value={s.airfoil} onInput={(e) => set({ ...s, airfoil: e.currentTarget.value })} />
          </label>
        </div>
      )}
    </>
  );

  const pts = res?.points ?? [];
  const hasCd = pts.length > 0 && pts.every((p) => p.cd != null);
  const st = res?.stability;
  const sm = st ? st.staticMargin * 100 : 0;
  const surfSeries: Series[] = res
    ? res.surfaces.filter((s) => !s.fin).map((s, k) => ({ x: pts.map((p) => p.alpha), y: pts.map((p) => p.surfCl[res.surfaces.indexOf(s)]), color: SURF_COLORS[k % 3], markers: true, label: s.name === "htail" ? t.surfHtail : t.surfWing }))
    : [];
  const aspan = pts.length ? [pts[0].alpha, pts[pts.length - 1].alpha] : [0, 1];

  const unstable = res?.warnings.includes("statically_unstable") || res?.warnings.includes("directionally_unstable");
  useSummary("navPlane", active, !busy && (res != null || error != null), error || !res ? t.sumError : unstable ? t.sumUnstable : `${t.staticMargin} ${num(sm, 0)} %`, error != null || !!unstable, ver);
  return (
    <div class="workspace">
      <aside class="inputs wide">
        <section>
          <h3>{t.surfWing}</h3>
          <p class="note">{t.planeWingNote}</p>
          <Num label={t.wingIncidence} unit="°" value={wingInc} set={setWingInc} />
        </section>
        <section>
          <h3>{t.tailSurfaces}</h3>
          {tailEditor(ht, setHt, false)}
          {tailEditor(vt, setVt, true)}
          <p class="note">{t.tailNote}</p>
          <div class="btnrow">
            <button class="plain" onClick={savePlane}>
              {t.savePlane}
            </button>
            <label class="plain filebtn">
              {t.openPlane}
              <input type="file" accept=".json" onChange={openPlane} />
            </label>
          </div>
          {fileError && <p class="error">{t.planeFileInvalid}</p>}
        </section>
        <section>
          <h3>{t.fuselage}</h3>
          <label class="check">
            <input type="checkbox" checked={fuse.on} onChange={(e) => setFuse({ ...fuse, on: e.currentTarget.checked })} />
            {t.fuselageOn}
          </label>
          <div class="grid2f">
            {fuse.on && (
              <>
                <Num label={t.length} q="len" value={fuse.length} set={(v) => setFuse({ ...fuse, length: v })} />
                <Num label={t.width} q="len" value={fuse.width} set={(v) => setFuse({ ...fuse, width: v })} />
                <Num label={t.finHeight} q="len" value={fuse.height} set={(v) => setFuse({ ...fuse, height: v })} />
                <label class="field">
                  <span>{t.crossSection}</span>
                  <select value={fuse.roundness} onChange={(e) => setFuse({ ...fuse, roundness: e.currentTarget.value })}>
                    <option value="round">{t.csRound}</option>
                    <option value="soft">{t.csSoft}</option>
                    <option value="box">{t.csBox}</option>
                  </select>
                </label>
              </>
            )}
            <Num label={t.extraCda} q="area" value={extra.cda} set={(v) => setExtra({ ...extra, cda: v })} />
            <Num label={t.interference} unit="%" value={extra.interference} set={(v) => setExtra({ ...extra, interference: v })} />
          </div>
          <p class="note">{t.fuselageNote}</p>
        </section>
        <section>
          <h3>{t.controlSurfaces}</h3>
          {(["elevator", "aileron", "rudder"] as CtlKind[])
            .filter((k) => (k === "elevator" ? ht.on : k === "rudder" ? vt.on : true))
            .map((k) => (
              <div key={k}>
                <label class="check">
                  <input type="checkbox" checked={ctl[k].on} onChange={(e) => setCtl({ ...ctl, [k]: { ...ctl[k], on: e.currentTarget.checked } })} />
                  {t[k]}
                </label>
                {ctl[k].on && (
                  <div class="grid2f">
                    {(
                      [
                        ["hinge", `${t.hinge} x/c`],
                        ["deflection", `${t.deflection} [°]`],
                        ["eta0", t.spanFrom],
                        ["eta1", t.spanTo],
                      ] as [keyof Ctl, string][]
                    ).map(([f, label]) => (
                      <Num key={f} label={label} value={ctl[k][f] as string} set={(v) => setCtl({ ...ctl, [k]: { ...ctl[k], [f]: v } })} />
                    ))}
                  </div>
                )}
              </div>
            ))}
          <p class="note">{t.controlNote}</p>
        </section>
        <section>
          <h3>{t.wingAnalysis}</h3>
          <div class="grid2f">
            <Num label={t.cgX} q="len" value={xRefText} set={setXRefText} optional placeholder={t.auto} />
            <Num label={t.takeoffMass} q="mass" ok={(v) => v > 0} value={massText} set={setMassText} optional placeholder={t.optional} />
            <NumV label={`${t.sideslip} β [°]`} step={1} min={-30} max={30} value={beta} set={setBeta} />
            <Num label={t.flightSpeed} q="speed" value={speed} set={setSpeed} />
            <Num label={t.altitude} q="alt" value={altitude} set={setAltitude} />
            {(["ixx", "iyy", "izz", "ixz"] as const).map((k) => (
              <Num key={k} label={`I${k.slice(1)}`} q="inertia" optional placeholder={res?.dynamics ? num(q.v("inertia", res.dynamics.inertia[k]), 4) : t.auto} value={inertia[k]} set={(v) => setInertia({ ...inertia, [k]: v })} />
            ))}
          </div>
          <p class="note">{t.inertiaNote}</p>
          <label class="check">
            <input type="checkbox" checked={viscous} onChange={(e) => setViscous(e.currentTarget.checked)} />
            {t.addProfileDrag}
          </label>
          <div class="row3">
            <NumV label={`α ${t.from}`} step={1} min={-90} max={90} value={aFrom} set={setAFrom} />
            <NumV label={`α ${t.to}`} step={1} min={-90} max={90} value={aTo} set={setATo} />
            <NumV label={t.step} step={0.25} min={0.1} max={30} value={aStep} set={setAStep} />
          </div>
          <p class="note">{t.planeMethodNote}</p>
        </section>
        {res && st && (
          <section>
            <h3>{t.stabilityTitle}</h3>
            <dl class="readout">
              <dt>CLα</dt>
              <dd>{num(st.clAlpha, 3)} /rad</dd>
              <dt>Cmα</dt>
              <dd>{num(st.cmAlpha, 3)} /rad</dd>
              <dt>{t.neutralPoint} x</dt>
              <dd>{q.f("len", st.xNp, q.u("len") === "m" ? 4 : 2)}</dd>
              <dt>{t.staticMargin}</dt>
              <dd>{num(sm, 1)} % MAC</dd>
              <dt>CYβ</dt>
              <dd>{num(st.cyBeta, 4)} /rad</dd>
              <dt>Clβ</dt>
              <dd>{num(st.clBeta, 4)} /rad</dd>
              <dt>Cnβ</dt>
              <dd>{num(st.cnBeta, 4)} /rad</dd>
              <dt>{t.panelCount}</dt>
              <dd>{res.panels}</dd>
            </dl>
            <p class="note">{t.stabilityNote}</p>
          </section>
        )}
      </aside>

      <div class={stale ? "plots stale" : "plots"}>
        {error && (
          <SolveError t={t} error={error} stale={stale} />
        )}
        {busy && <p class="note">{viscous ? t.computingPolars : t.computing}</p>}
        <div class="pair">
          <Plot title={t.topView} height={260} equalAspect xLabel={`y [${q.u("len")}]`} yLabel={`−x [${q.u("len")}]`} series={top} />
          {res && (
            <div class="view-group">
              <div class="view-opts">
                <label class="field">
                  <span>{t.surfaceColor}</span>
                  <select value={view.color} onChange={(e) => setView({ ...view, color: e.currentTarget.value })}>
                    <option value="dcp">{t.colorDcp}</option>
                    <option value="heat">{t.colorHeat}</option>
                  </select>
                </label>
                <Num label={`${t.viewAlpha} [°]`} value={view.alpha} set={(v) => setView({ ...view, alpha: v })} />
                <label class="check">
                  <input type="checkbox" checked={view.lines} onChange={(e) => setView({ ...view, lines: e.currentTarget.checked })} />
                  {t.streamlines}
                </label>
              </div>
              <View3D
                quads={res.view.quads.map((q) => q.p)}
                values={heatOn ? res.view.heat : res.view.quads.map((q) => q.dcp)}
                color={(v) => `rgb(${ramp(stops, (v - cLo) / (cHi - cLo || 1)).join(",")})`}
                lines={res.view.lines}
                height={360}
                label={`${t.view3d}: ${heatOn ? t.colorHeat : "ΔCp"}, α = ${num(res.view.alpha, 1)}°`}
                resetLabel={t.resetView}
              />
              <ColorBar stops={stops} lo={cLo} hi={cHi} unit={heatOn ? "W/(m²·K)" : "ΔCp"} digits={heatOn ? 0 : 2} />
            </div>
          )}
        </div>
        {res && (
          <>
            {heatOn && <Bands t={t} untested={t.bandHeat3d} />}
            {(heatOn || view.lines) && <p class="note">{heatOn ? t.heat3dNote : ""} {view.lines ? t.lines3dNote : ""}</p>}
            {res.warnings.includes("statically_unstable") && <p class="error">{t.warnUnstable}</p>}
            {res.warnings.includes("directionally_unstable") && <p class="error">{t.warnDirUnstable}</p>}
            <Bands t={t} items={[t.bandSlope, t.bandPlane]} />
            <h3>{t.fixedTrim}</h3>
            {res.trim ? (
              <dl class="readout big four">
                <dt>{t.trimAlpha}</dt>
                <dd>{num(res.trim.alpha, 2)}°</dd>
                <dt>{t.trimCl}</dt>
                <dd>{num(res.trim.cl, 4)}</dd>
                <dt>{t.staticMargin}</dt>
                <dd>{num(sm, 1)} %</dd>
                <dt>{t.trimSpeed}</dt>
                <dd>{q.f("speed", res.trim.speed, 1)}</dd>
              </dl>
            ) : (
              <p class="error">{t.noTrim}</p>
            )}
            {res.trim && res.trim.cl < 0 && <p class="error">{t.trimNegative}</p>}
            {beta !== 0 && pts.length > 0 && (
              <p class="note">
                β = {num(beta, 1)}°, α = {num(pts[0].alpha, 1)}°: CY {num(pts[0].cy, 5)}, Cl {num(pts[0].cRoll, 5)}, Cn {num(pts[0].cn, 5)}
              </p>
            )}
            {res.warnings.includes("polar_missing") && <p class="error">{t.polarMissing}</p>}
            {res.warnings.includes("no_elevator_trim") && <p class="error">{t.noElevatorTrim}</p>}
            {res.warnings.includes("trim_stalled") && <p class="error">{t.trimStalled}</p>}
            {res.level && (
              <>
                <h3>
                  {t.levelFlight}, {q.f("speed", res.level.speed, 1)}
                </h3>
                <dl class="readout big four">
                  <dt>α</dt>
                  <dd>{num(res.level.alpha, 2)}°</dd>
                  <dt>{t.elevator}</dt>
                  <dd>{num(res.level.elevator, 2)}°</dd>
                  <dt>CL</dt>
                  <dd>{num(res.level.cl, 3)}</dd>
                  <dt>{res.level.cdv != null ? "L/D" : "CDi"}</dt>
                  <dd>{res.level.cdv != null ? num(res.level.ld, 1) : num(res.level.cdi, 5)}</dd>
                </dl>
                {res.level.cdv != null && (
                  <p class="note">
                    {t.dragForce} {q.f("force", res.level.drag, 2)}, {t.dragPower} {num(res.level.power, 1)} W. {res.fuselage ? t.withFuselage : t.noFuselage}
                  </p>
                )}
              </>
            )}
            {res.dynamics && (
              <>
                <h3>
                  {t.dynamicModes}, {q.f("speed", res.dynamics.speed, 1)}
                </h3>
                <div class="table-wrap">
                  <table class="results">
                    <thead>
                      <tr>
                        <th>{t.mode}</th>
                        <th>λ [1/s]</th>
                        <th>{t.frequency} [Hz]</th>
                        <th>{t.damping} ζ</th>
                        <th>{t.halfTime} [s]</th>
                      </tr>
                    </thead>
                    <tbody>
                      {[...res.dynamics.longitudinal, ...res.dynamics.lateral].map((m, k) => (
                        <tr key={k}>
                          <td>{t[`mode_${m.name}`]}</td>
                          <td>
                            {num(m.re, 3)}
                            {m.im > 0 && ` ± ${num(m.im, 3)}i`}
                          </td>
                          <td>{m.freq != null ? num(m.freq, 3) : "—"}</td>
                          <td>{m.zeta != null ? num(m.zeta, 3) : "—"}</td>
                          <td>
                            {m.tHalf != null ? num(m.tHalf, 2) : "—"}
                            {m.re > 0 && ` (${t.doubles})`}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
                <p class="note">
                  {res.dynamics.inertiaEstimated && t.inertiaEstimated} {t.modesNote}
                </p>
              </>
            )}
            {res.controls.length > 0 && (
              <>
                <h3>{t.controlEffect}</h3>
                <div class="table-wrap">
                  <table class="results">
                    <thead>
                      <tr>
                        <th />
                        <th>CL</th>
                        <th>Cm</th>
                        <th>CY</th>
                        <th>Cl</th>
                        <th>Cn</th>
                      </tr>
                    </thead>
                    <tbody>
                      {res.controls.map((c) => (
                        <tr key={c.kind}>
                          <td>{t[c.kind]}</td>
                          {[c.cl, c.cm, c.cy, c.cRoll, c.cn].map((v, k) => (
                            <td key={k}>{Math.abs(v) < 5e-6 ? "0" : num(v, 5)}</td>
                          ))}
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </>
            )}
            {res.clMax && (
              <p class="note">
                {t.clMaxCritical}: {num(res.clMax.cl, 2)} (α = {num(res.clMax.alpha, 1)}°)
              </p>
            )}
            <div class="btnrow">
              <button class="plain" onClick={exportCsv}>
                {t.exportTable}
              </button>
            </div>
            <div class="grid2">
              <Plot title={t.cmAlphaTitle} height={240} xLabel="α [°]" yLabel="Cm" series={[{ x: aspan, y: [0, 0], color: "var(--rule)", width: 1 }, { x: pts.map((p) => p.alpha), y: pts.map((p) => p.cm), color: "var(--data)", markers: true }]} />
              <Plot title="CL – α" height={240} xLabel="α [°]" yLabel="CL" series={[{ x: pts.map((p) => p.alpha), y: pts.map((p) => p.cl), color: "var(--data)", markers: true }]} />
              <Plot title={t.surfaceContrib} height={240} xLabel="α [°]" yLabel="CL" series={surfSeries} />
              <Plot title={hasCd ? "CL – CD" : "CL – CDi"} height={240} xLabel={hasCd ? "CD" : "CDi"} yLabel="CL" series={[{ x: pts.map((p) => p.cd ?? p.cdi), y: pts.map((p) => p.cl), color: "var(--data)", markers: true }]} />
              {hasCd && <Plot title="L/D – α" height={240} xLabel="α [°]" yLabel="L/D" series={[{ x: pts.map((p) => p.alpha), y: pts.map((p) => p.cl / (p.cd ?? 1)), color: "var(--data)", markers: true }]} />}
            </div>
          </>
        )}
      </div>
    </div>
  );
}
