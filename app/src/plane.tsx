// Uçak çalışma alanı: kanat + yatay kuyruk + dikey kuyruk tek VLM'de,
// denge (trim), nötr nokta, statik pay ve yanal-yönsel türevler.
import { useEffect, useRef, useState } from "preact/hooks";
import { call } from "./api";
import { Plot, Series } from "./plot";
import { View3D } from "./view3d";
import { Strings } from "./i18n";
import { airfoilSpec, num, parseNum, Row } from "./wing";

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

interface PlaneResult {
  reference: { area: number; span: number; mac: number; macXLe: number; macY: number; aspectRatio: number };
  xRef: number;
  panels: number;
  beta: number;
  surfaces: { name: string; fin: boolean }[];
  points: PlanePoint[];
  stability: { clAlpha: number; cmAlpha: number; xNp: number; staticMargin: number; cyBeta: number; clBeta: number; cnBeta: number };
  trim: { alpha: number; cl: number; cdi: number; speed: number | null } | null;
  level: { speed: number; alpha: number; elevator: number; cl: number; cdi: number; cdv: number | null; ld: number; drag: number; power: number } | null;
  dynamics: { speed: number; alpha: number; inertiaEstimated: boolean; inertia: { ixx: number; iyy: number; izz: number; ixz: number }; longitudinal: Mode[]; lateral: Mode[]; derivatives: Record<"clQ" | "cmQ" | "cyP" | "clP" | "cnP" | "cyR" | "clR" | "cnR", number> } | null;
  controls: { kind: CtlKind; cl: number; cm: number; cy: number; cRoll: number; cn: number }[];
  view: { alpha: number; quads: { p: number[][]; dcp: number }[] };
  warnings: string[];
}

const DEFAULT_HT: Tail = { on: true, span: "0.60", root: "0.16", tip: "0.11", sweep: "0.03", x: "0.95", z: "0.05", incidence: "-1", airfoil: "0009" };
const DEFAULT_VT: Tail = { on: true, span: "0.22", root: "0.18", tip: "0.10", sweep: "0.08", x: "0.93", z: "0.05", incidence: "0", airfoil: "0009" };
const SURF_COLORS = ["var(--data)", "var(--test)", "var(--ink-2)"];

export function PlaneWorkspace({ t, wingRows, onWingRows }: { t: Strings; wingRows: Row[]; onWingRows: (rows: Row[]) => void }) {
  const [wingInc, setWingInc] = useState("2");
  const [ht, setHt] = useState<Tail>(DEFAULT_HT);
  const [vt, setVt] = useState<Tail>(DEFAULT_VT);
  const [xRefText, setXRefText] = useState("");
  const [massText, setMassText] = useState("1.5");
  const [beta, setBeta] = useState(0);
  const [ctl, setCtl] = useState(DEFAULT_CTL);
  const [speed, setSpeed] = useState("13");
  const [altitude, setAltitude] = useState("0");
  const [viscous, setViscous] = useState(false);
  const [inertia, setInertia] = useState({ ixx: "", iyy: "", izz: "", ixz: "" });
  const [aFrom, setAFrom] = useState(-4);
  const [aTo, setATo] = useState(10);
  const [aStep, setAStep] = useState(2);
  const [res, setRes] = useState<PlaneResult | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const req = useRef(0);

  const tailSections = (s: Tail, fin: boolean) => {
    const [span, root, tip, sweep] = [s.span, s.root, s.tip, s.sweep].map(parseNum);
    const a = airfoilSpec(s.airfoil);
    return [
      { y: 0, chord: root, offset: 0, dihedral: 0, twist: 0, airfoil: a },
      { y: fin ? span : span / 2, chord: tip, offset: sweep, dihedral: 0, twist: 0, airfoil: a },
    ];
  };

  useEffect(() => {
    const id = ++req.current;
    const timer = setTimeout(() => {
      const wing = wingRows.map((r) => ({ y: parseNum(r.y), chord: parseNum(r.chord), offset: parseNum(r.offset), dihedral: parseNum(r.dihedral), twist: parseNum(r.twist), airfoil: airfoilSpec(r.airfoil) }));
      const nums = [wingInc, ...[ht, vt].flatMap((s) => (s.on ? [s.span, s.root, s.tip, s.sweep, s.x, s.z, s.incidence] : []))].map(parseNum);
      if (nums.some((v) => !Number.isFinite(v)) || wing.some((s) => [s.y, s.chord, s.offset, s.dihedral, s.twist].some((v) => !Number.isFinite(v)))) {
        setError(t.wingInvalidNumber);
        return;
      }
      const surfaces: object[] = [{ name: t.surfWing, kind: "wing", sections: wing, x: 0, z: 0, incidence: parseNum(wingInc) }];
      if (ht.on) surfaces.push({ name: t.surfHtail, kind: "htail", sections: tailSections(ht, false), x: parseNum(ht.x), z: parseNum(ht.z), incidence: parseNum(ht.incidence) });
      if (vt.on) surfaces.push({ name: t.surfFin, kind: "fin", sections: tailSections(vt, true), x: parseNum(vt.x), z: parseNum(vt.z), incidence: 0 });
      const alphas: number[] = [];
      for (let a = aFrom; a <= aTo + 1e-9 && alphas.length < 40 && aStep > 0; a += aStep) alphas.push(Math.round(a * 1000) / 1000);
      const mass = massText.trim() === "" ? undefined : parseNum(massText);
      const xRef = xRefText.trim() === "" ? undefined : parseNum(xRefText);
      const controls = (Object.keys(ctl) as CtlKind[])
        .filter((k) => ctl[k].on)
        .map((k) => ({ kind: k, hinge: parseNum(ctl[k].hinge), eta0: parseNum(ctl[k].eta0), eta1: parseNum(ctl[k].eta1), deflection: parseNum(ctl[k].deflection) }));
      if (controls.some((c) => ![c.hinge, c.eta0, c.eta1, c.deflection].every(Number.isFinite)) || !Number.isFinite(parseNum(speed)) || !Number.isFinite(parseNum(altitude))) {
        setError(t.planeInvalidNumber);
        return;
      }
      // Ixx, Iyy, Izz birlikte verilirse kullanılır; yoksa kestirim
      const given = [inertia.ixx, inertia.iyy, inertia.izz].every((v) => v.trim() !== "" && parseNum(v) > 0);
      setBusy(true);
      call<PlaneResult>("plane_solve", {
        surfaces,
        alphas,
        beta,
        controls,
        speed: parseNum(speed),
        altitude: parseNum(altitude),
        viscous,
        inertia: given ? { ixx: parseNum(inertia.ixx), iyy: parseNum(inertia.iyy), izz: parseNum(inertia.izz), ixz: parseNum(inertia.ixz || "0") || 0 } : undefined,
        nc: 10,
        nHalf: 16,
        mass: mass != null && Number.isFinite(mass) && mass > 0 ? mass : undefined,
        xRef: xRef != null && Number.isFinite(xRef) ? xRef : undefined,
      })
        .then((r) => {
          if (id !== req.current) return;
          setRes(r);
          setError(null);
        })
        .catch((e) => id === req.current && setError(String(e)))
        .finally(() => id === req.current && setBusy(false));
    }, 300);
    return () => clearTimeout(timer);
  }, [wingRows, wingInc, ht, vt, xRefText, massText, beta, aFrom, aTo, aStep, ctl, speed, altitude, viscous, inertia]);

  const download = (text: string, name: string, type: string) => {
    const a = document.createElement("a");
    a.href = URL.createObjectURL(new Blob([text], { type }));
    a.download = name;
    a.click();
    URL.revokeObjectURL(a.href);
  };
  const savePlane = () =>
    download(JSON.stringify({ format: "GR-343 aircraft", version: 1, wingRows, wingInc, ht, vt, ctl, xRef: xRefText, mass: massText, inertia, speed, altitude, viscous, beta, alpha: { from: aFrom, to: aTo, step: aStep } }, null, 2), "aircraft.gr343.json", "application/json");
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
      setBeta(d.beta ?? 0);
      if (d.alpha) (setAFrom(d.alpha.from), setATo(d.alpha.to), setAStep(d.alpha.step));
      setError(null);
    } catch {
      setError(t.planeFileInvalid);
    }
    input.value = "";
  };
  const exportCsv = () => {
    if (!res) return;
    const lines = ["alpha,CL,CDi,CDv,CD,Cm,CY,Cl_roll,Cn,V_level,stalled_strips"];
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
      top.push({ x: [...ys, ys[0]], y: [...xs, xs[0]].map((x) => -x), color, width: 1.3 });
      top.push({ x: [...ys, ys[0]].map((y) => -y), y: [...xs, xs[0]].map((x) => -x), color, width: 1.3 });
    };
    const wing = wingRows.map((r) => ({ y: parseNum(r.y), chord: parseNum(r.chord), offset: parseNum(r.offset) }));
    if (wing.every((s) => Number.isFinite(s.y + s.chord + s.offset))) outline(wing, 0, "var(--ink)");
    if (ht.on) {
      const s = tailSections(ht, false);
      if (s.every((q) => Number.isFinite(q.y + q.chord + q.offset))) outline(s, parseNum(ht.x), "var(--ink)");
    }
    if (vt.on) {
      const [x0, c] = [parseNum(vt.x), parseNum(vt.root)];
      if (Number.isFinite(x0 + c)) top.push({ x: [0, 0], y: [-x0, -(x0 + c)], color: "var(--ink)", width: 3 });
    }
    if (res) {
      top.push({ x: [0], y: [-res.xRef], color: "var(--test)", markers: true, noLine: true, label: t.cgLabel });
      top.push({ x: [0], y: [-res.stability.xNp], color: "var(--data)", markers: true, noLine: true, label: t.neutralPoint });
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
              ["span", `${fin ? t.finHeight : t.span} [m]`],
              ["root", `${t.rootChord} [m]`],
              ["tip", `${t.tipChord} [m]`],
              ["sweep", `${t.tipLeOffset} [m]`],
              ["x", `${t.leX} [m]`],
              ["z", `${t.leZ} [m]`],
              ...(fin ? [] : [["incidence", `${t.incidence} [°]`]]),
              ["airfoil", t.airfoil],
            ] as [keyof Tail, string][]
          ).map(([k, label]) => (
            <label class="field" key={k}>
              <span>{label}</span>
              <input value={s[k] as string} inputMode={k === "airfoil" ? "text" : "decimal"} onInput={(e) => set({ ...s, [k]: e.currentTarget.value })} />
            </label>
          ))}
        </div>
      )}
    </>
  );

  const pts = res?.points ?? [];
  const hasCd = pts.length > 0 && pts.every((p) => p.cd != null);
  const st = res?.stability;
  const sm = st ? st.staticMargin * 100 : 0;
  const surfSeries: Series[] = res
    ? res.surfaces.filter((s) => !s.fin).map((s, k) => ({ x: pts.map((p) => p.alpha), y: pts.map((p) => p.surfCl[res.surfaces.indexOf(s)]), color: SURF_COLORS[k % 3], markers: true, label: s.name }))
    : [];
  const aspan = pts.length ? [pts[0].alpha, pts[pts.length - 1].alpha] : [0, 1];

  return (
    <div class="workspace">
      <aside class="inputs wide">
        <section>
          <h3>{t.surfWing}</h3>
          <p class="note">{t.planeWingNote}</p>
          <label class="field">
            <span>{t.wingIncidence} [°]</span>
            <input inputMode="decimal" value={wingInc} onInput={(e) => setWingInc(e.currentTarget.value)} />
          </label>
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
                      <label class="field" key={f}>
                        <span>{label}</span>
                        <input inputMode="decimal" value={ctl[k][f] as string} onInput={(e) => setCtl({ ...ctl, [k]: { ...ctl[k], [f]: e.currentTarget.value } })} />
                      </label>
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
            <label class="field">
              <span>{t.cgX}</span>
              <input inputMode="decimal" placeholder={res ? num(res.xRef, 4) : t.auto} value={xRefText} onInput={(e) => setXRefText(e.currentTarget.value)} />
            </label>
            <label class="field">
              <span>{t.massKg}</span>
              <input inputMode="decimal" placeholder={t.optional} value={massText} onInput={(e) => setMassText(e.currentTarget.value)} />
            </label>
            <label class="field">
              <span>{t.sideslip} β [°]</span>
              <input type="number" step={1} min={-30} max={30} value={beta} onInput={(e) => setBeta(Number(e.currentTarget.value) || 0)} />
            </label>
            <label class="field">
              <span>{t.flightSpeed} [m/s]</span>
              <input inputMode="decimal" value={speed} onInput={(e) => setSpeed(e.currentTarget.value)} />
            </label>
            <label class="field">
              <span>{t.altitude} [m]</span>
              <input inputMode="decimal" value={altitude} onInput={(e) => setAltitude(e.currentTarget.value)} />
            </label>
            {(["ixx", "iyy", "izz", "ixz"] as const).map((k) => (
              <label class="field" key={k}>
                <span>I{k.slice(1)} [kg·m²]</span>
                <input inputMode="decimal" placeholder={res?.dynamics ? num(res.dynamics.inertia[k], 4) : t.auto} value={inertia[k]} onInput={(e) => setInertia({ ...inertia, [k]: e.currentTarget.value })} />
              </label>
            ))}
          </div>
          <p class="note">{t.inertiaNote}</p>
          <label class="check">
            <input type="checkbox" checked={viscous} onChange={(e) => setViscous(e.currentTarget.checked)} />
            {t.addProfileDrag}
          </label>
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
              <dd>{num(st.xNp, 4)} m</dd>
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

      <div class="plots">
        {error && <p class="error">{error}</p>}
        {busy && <p class="note">{viscous ? t.computingPolars : t.computing}</p>}
        <Plot title={t.topView} height={260} equalAspect xLabel="y [m]" yLabel="−x [m]" series={top} />
        {res && (
          <>
            <View3D quads={res.view.quads.map((q) => q.p)} values={res.view.quads.map((q) => q.dcp)} height={320} label={`${t.view3d}: ΔCp, α = ${num(res.view.alpha, 1)}°`} resetLabel={t.resetView} />
            {res.warnings.includes("statically_unstable") && <p class="error">{t.warnUnstable}</p>}
            {res.warnings.includes("directionally_unstable") && <p class="error">{t.warnDirUnstable}</p>}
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
                <dd>{res.trim.speed != null ? `${num(res.trim.speed, 1)} m/s` : "—"}</dd>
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
            {res.warnings.includes("no_elevator_trim") && <p class="error">{t.noElevatorTrim}</p>}
            {res.warnings.includes("trim_stalled") && <p class="error">{t.trimStalled}</p>}
            {res.level && (
              <>
                <h3>
                  {t.levelFlight}, {num(res.level.speed, 1)} m/s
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
                    {t.dragForce} {num(res.level.drag, 2)} N, {t.dragPower} {num(res.level.power, 1)} W. {t.noFuselage}
                  </p>
                )}
              </>
            )}
            {res.dynamics && (
              <>
                <h3>
                  {t.dynamicModes}, {num(res.dynamics.speed, 1)} m/s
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
            <div class="btnrow">
              <button class="plain" onClick={exportCsv}>
                {t.exportCsv}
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
