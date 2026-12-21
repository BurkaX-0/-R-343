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

interface PlanePoint {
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
  view: { alpha: number; quads: { p: number[][]; dcp: number }[] };
  warnings: string[];
}

const DEFAULT_HT: Tail = { on: true, span: "0.60", root: "0.16", tip: "0.11", sweep: "0.03", x: "0.95", z: "0.05", incidence: "-1", airfoil: "0009" };
const DEFAULT_VT: Tail = { on: true, span: "0.22", root: "0.18", tip: "0.10", sweep: "0.08", x: "0.93", z: "0.05", incidence: "0", airfoil: "0009" };
const SURF_COLORS = ["var(--data)", "var(--test)", "var(--ink-2)"];

export function PlaneWorkspace({ t, wingRows }: { t: Strings; wingRows: Row[] }) {
  const [wingInc, setWingInc] = useState("2");
  const [ht, setHt] = useState<Tail>(DEFAULT_HT);
  const [vt, setVt] = useState<Tail>(DEFAULT_VT);
  const [xRefText, setXRefText] = useState("");
  const [massText, setMassText] = useState("1.5");
  const [beta, setBeta] = useState(0);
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
      setBusy(true);
      call<PlaneResult>("plane_solve", {
        surfaces,
        alphas,
        beta,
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
  }, [wingRows, wingInc, ht, vt, xRefText, massText, beta, aFrom, aTo, aStep]);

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
        {busy && <p class="note">{t.computing}</p>}
        <Plot title={t.topView} height={260} equalAspect xLabel="y [m]" yLabel="−x [m]" series={top} />
        {res && (
          <>
            <View3D quads={res.view.quads.map((q) => q.p)} values={res.view.quads.map((q) => q.dcp)} height={320} label={`${t.view3d}: ΔCp, α = ${num(res.view.alpha, 1)}°`} resetLabel={t.resetView} />
            {res.warnings.includes("statically_unstable") && <p class="error">{t.warnUnstable}</p>}
            {res.warnings.includes("directionally_unstable") && <p class="error">{t.warnDirUnstable}</p>}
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
            <div class="grid2">
              <Plot title={t.cmAlphaTitle} height={240} xLabel="α [°]" yLabel="Cm" series={[{ x: aspan, y: [0, 0], color: "var(--rule)", width: 1 }, { x: pts.map((p) => p.alpha), y: pts.map((p) => p.cm), color: "var(--data)", markers: true }]} />
              <Plot title="CL – α" height={240} xLabel="α [°]" yLabel="CL" series={[{ x: pts.map((p) => p.alpha), y: pts.map((p) => p.cl), color: "var(--data)", markers: true }]} />
              <Plot title={t.surfaceContrib} height={240} xLabel="α [°]" yLabel="CL" series={surfSeries} />
              <Plot title="CL – CDi" height={240} xLabel="CDi" yLabel="CL" series={[{ x: pts.map((p) => p.cdi), y: pts.map((p) => p.cl), color: "var(--data)", markers: true }]} />
            </div>
          </>
        )}
      </div>
    </div>
  );
}
