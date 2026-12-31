// Profil çalışma alanı: geometri, viskoz olmayan / viskoz analiz, polarlar.
import { useEffect, useMemo, useRef, useState } from "preact/hooks";
import { useField } from "./project";
import { Num } from "./unitsys";
import { saveText } from "./files";
import { AirfoilData, InviscidResult, PolarPoint, ViscousResult, call } from "./api";
import { Plot, Series } from "./plot";
import { Strings } from "./i18n";

// Tipografik eksi işareti (U+2212)
const num = (v: number, d: number) => v.toFixed(d).replace("-", "\u2212");
const pct = (v: number) => `${num(v * 100, 2)} %`;
/** 1000000 → "1·10⁶" */
const SUP = "⁰¹²³⁴⁵⁶⁷⁸⁹";
export function fmtRe(re: number): string {
  if (!(re > 0)) return "—";
  const e = Math.floor(Math.log10(re));
  const m = re / 10 ** e;
  return `${m.toFixed(2).replace(/\.?0+$/, "")}·10${String(e).split("").map((c) => SUP[+c]).join("")}`;
}
const parseNum = (s: string) => Number(s.trim().replace(",", "."));

const POLAR_COLORS = ["#2a5c8a", "#d4461a", "#3d7a4a", "#7a5899", "#8a6a1c", "#1e2833"];

type Mode = "inviscid" | "viscous";
type View = "point" | "polar";
type BlQty = "cf" | "hk" | "theta" | "dstar" | "ue";

type Source = "naca" | "lib" | "file";

interface LibItem {
  id: string;
  title: string;
  t: number;
  m: number;
}

interface PolarSummary {
  clMax: number;
  alphaClMax: number;
  stallInRange: boolean;
  cdMin: number;
  clAtCdMin: number;
  ldMax: number;
  alphaLdMax: number;
  liftSlope: number | null;
  alphaZeroLift: number | null;
  cm0: number | null;
}

interface StoredPolar {
  summary?: PolarSummary | null;
  label: string;
  color: string;
  pts: PolarPoint[];
}

export function AirfoilWorkspace({ t }: { t: Strings }) {
  // ---- geometri ----
  const [designation, setDesignation] = useField("airfoil.designation", "2412");
  const [vertical, setVertical] = useField("airfoil.vertical", false);
  const [closedTe, setClosedTe] = useField("airfoil.closedTe", false);
  const [panels, setPanels] = useField("airfoil.panels", 160);
  const [fileText, setFileText] = useField<string | null>("airfoil.fileText", null);
  const [source, setSource] = useField<Source>("airfoil.source", "naca");
  const [libQuery, setLibQuery] = useState("");
  const [libTMin, setLibTMin] = useState("");
  const [libTMax, setLibTMax] = useState("");
  const [libHits, setLibHits] = useState<{ total: number; items: LibItem[] }>({ total: 0, items: [] });
  const [libId, setLibId] = useField("airfoil.libId", "e387");
  const [baseFoil, setBaseFoil] = useState<AirfoilData | null>(null);
  const [foil, setFoil] = useState<AirfoilData | null>(null);
  // ---- geometri düzenleme (boş alan = değiştirme) ----
  const [editT, setEditT] = useField("airfoil.editT", "");
  const [editM, setEditM] = useField("airfoil.editM", "");
  const [flapDeg, setFlapDeg] = useField("airfoil.flapDeg", "");
  const [hingeX, setHingeX] = useField("airfoil.hingeX", "0.75");
  // ---- analiz ----
  const [mode, setMode] = useField<Mode>("airfoil.mode", "viscous");
  const [view, setView] = useState<View>("point");
  const [alpha, setAlpha] = useField("airfoil.alpha", 4);
  const [reText, setReText] = useField("airfoil.reText", "1e6");
  const [ncrit, setNcrit] = useField("airfoil.ncrit", 9);
  const [xtrU, setXtrU] = useField("airfoil.xtrU", 1);
  const [xtrL, setXtrL] = useField("airfoil.xtrL", 1);
  const [xfoilMode, setXfoilMode] = useField("airfoil.xfoilMode", false);
  const [inv, setInv] = useState<InviscidResult | null>(null);
  const [visc, setVisc] = useState<ViscousResult | null>(null);
  const [busy, setBusy] = useState(false);
  const [blQty, setBlQty] = useState<BlQty>("cf");
  // ---- Re hesaplayıcı ----
  const [showReCalc, setShowReCalc] = useState(false);
  const [chord, setChord] = useField("airfoil.chord", 0.25);
  const [speed, setSpeed] = useField("airfoil.speed", 15);
  const [altitude, setAltitude] = useField("airfoil.altitude", 0);
  const [reCalc, setReCalc] = useState<number | null>(null);
  const [machCalc, setMachCalc] = useState<number | null>(null);
  const [machText, setMachText] = useField("airfoil.machText", "0");
  // ---- polar ----
  const [aFrom, setAFrom] = useField("airfoil.aFrom", -4);
  const [aTo, setATo] = useField("airfoil.aTo", 12);
  const [aStep, setAStep] = useField("airfoil.aStep", 1);
  const [polars, setPolars] = useState<StoredPolar[]>([]);
  const [polarBusy, setPolarBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const reqId = useRef(0);

  // Birden çok Re: ";" veya boşlukla ayrılır (virgül ondalık ayıracı olabilir)
  const reList = reText.split(/[;\s]+/).filter((v) => v !== "").map(parseNum);
  const re = reList[0] ?? NaN;
  const reValid = reList.length > 0 && reList.length <= 6 && reList.every((r) => Number.isFinite(r) && r >= 1e3 && r <= 1e9);

  useEffect(() => {
    const req =
      source === "file" && fileText
        ? call<AirfoilData>("load_dat", { text: fileText, panels })
        : source === "lib"
          ? call<AirfoilData>("lib_load", { id: libId, panels })
          : call<AirfoilData>("naca", { designation, verticalThickness: vertical, closedTe, panels });
    req.then((f) => (setBaseFoil(f), setError(null))).catch((e) => setError(String(e.message ?? e)));
  }, [source, designation, vertical, closedTe, panels, fileText, libId]);

  // Geometri düzenleme: hedef kalınlık/kamber (%) ve flap
  const editActive = editT.trim() !== "" || editM.trim() !== "" || (flapDeg.trim() !== "" && parseNum(flapDeg) !== 0);
  useEffect(() => {
    if (!baseFoil) return;
    if (!editActive) {
      setFoil(baseFoil);
      return;
    }
    const tT = editT.trim() === "" ? NaN : parseNum(editT) / 100;
    const tM = editM.trim() === "" ? NaN : parseNum(editM) / 100;
    const ts = Number.isFinite(tT) ? tT / baseFoil.maxThickness : 1;
    let cs = 1;
    if (Number.isFinite(tM)) {
      if (Math.abs(baseFoil.maxCamber) < 1e-4) {
        setError(t.noCamberToScale);
        return;
      }
      cs = tM / baseFoil.maxCamber;
    }
    const fd = flapDeg.trim() === "" ? 0 : parseNum(flapDeg);
    const hx = parseNum(hingeX);
    if (![ts, cs, fd, hx].every(Number.isFinite)) return;
    const timer = setTimeout(() => {
      call<AirfoilData>("edit_airfoil", {
        name: baseFoil.name, x: baseFoil.x, y: baseFoil.y,
        thicknessScale: ts, camberScale: cs, flapDeg: fd, hingeX: hx, panels,
      })
        .then((f) => (setFoil(f), setError(null)))
        .catch((e) => setError(String(e.message ?? e)));
    }, 200);
    return () => clearTimeout(timer);
  }, [baseFoil, editT, editM, flapDeg, hingeX]);

  // Kütüphane araması (yazarken, kısa gecikmeyle)
  useEffect(() => {
    if (source !== "lib") return;
    const pctOrNull = (s: string) => (s.trim() === "" || !Number.isFinite(parseNum(s)) ? undefined : parseNum(s) / 100);
    const timer = setTimeout(() => {
      call<{ total: number; items: LibItem[] }>("lib_search", { query: libQuery, limit: 300, tMin: pctOrNull(libTMin), tMax: pctOrNull(libTMax) })
        .then(setLibHits)
        .catch((e) => setError(String(e.message ?? e)));
    }, 120);
    return () => clearTimeout(timer);
  }, [source, libQuery, libTMin, libTMax]);

  const mach = parseNum(machText);
  const machValid = Number.isFinite(mach) && mach >= 0 && mach <= 0.8;
  const viscArgs = () => ({ x: foil!.x, y: foil!.y, re, ncrit, xtrUpper: xtrU, xtrLower: xtrL, xfoilMode, mach: machValid ? mach : 0 });

  // Tek nokta analizi (girdiler değişince, kısa gecikmeyle)
  useEffect(() => {
    if (!foil || !Number.isFinite(alpha)) return;
    const id = ++reqId.current;
    const timer = setTimeout(() => {
      if (mode === "inviscid") {
        if (!machValid) return;
        call<InviscidResult[]>("inviscid", { x: foil.x, y: foil.y, alphas: [alpha], mach })
          .then((r) => id === reqId.current && (setInv(r[0]), setVisc(null), setError(null)))
          .catch((e) => setError(String(e.message ?? e)));
      } else {
        if (!reValid) return;
        setBusy(true);
        call<ViscousResult>("viscous", { ...viscArgs(), alpha })
          .then((r) => id === reqId.current && (setVisc(r), setInv(null), setError(null)))
          .catch((e) => setError(String(e.message ?? e)))
          .finally(() => id === reqId.current && setBusy(false));
      }
    }, 250);
    return () => clearTimeout(timer);
  }, [foil, alpha, mode, reText, ncrit, xtrU, xtrL, xfoilMode, machText]);

  // Re hesaplayıcı
  useEffect(() => {
    if (!showReCalc) return;
    call<{ kinematicViscosity: number; speedOfSound: number }>("atmosphere", { altitudeM: altitude })
      .then((a) => (setReCalc((speed * chord) / a.kinematicViscosity), setMachCalc(speed / a.speedOfSound)))
      .catch(() => (setReCalc(null), setMachCalc(null)));
  }, [showReCalc, chord, speed, altitude]);

  const le = useMemo(() => (foil ? foil.x.indexOf(Math.min(...foil.x)) : 0), [foil]);

  const onFile = async (e: Event) => {
    const f = (e.currentTarget as HTMLInputElement).files?.[0];
    if (f) {
      setFileText(await f.text());
      setSource("file");
    }
  };

  const download = (text: string, name: string, type = "text/plain") => void saveText(text, name, type);
  const safe = (s: string) => s.replace(/[^A-Za-z0-9_-]+/g, "_");

  const exportDat = async () => {
    if (!foil) return;
    download(await call<string>("export_dat", { name: foil.name, x: foil.x, y: foil.y }), `${safe(foil.name)}.dat`);
  };

  const [cadChord, setCadChord] = useField("airfoil.cadChord", "250");
  const exportCad = async (format: "dxf" | "xyz") => {
    if (!foil) return;
    try {
      const c = Number(cadChord.replace(",", "."));
      download(await call<string>("export_dxf", { name: foil.name, x: foil.x, y: foil.y, chordMm: c, format }), `${safe(foil.name)}_${c}mm.${format === "dxf" ? "dxf" : "txt"}`);
    } catch (e) {
      setError(String(e));
    }
  };

  const conditions = (r: number = re) => `Re = ${fmtRe(r)}${machValid && mach > 0 ? `, M = ${num(mach, 2)}` : ""}, Ncrit = ${ncrit}${xfoilMode ? ", XFOIL" : ""}`;

  const runPolar = async () => {
    if (!foil || !reValid || aStep <= 0 || aTo < aFrom) return;
    const alphas: number[] = [];
    for (let a = aFrom; a <= aTo + 1e-9 && alphas.length < 200; a += aStep) alphas.push(Math.round(a * 1000) / 1000);
    setPolarBusy(true);
    try {
      for (const r of reList) {
        const pts = await call<PolarPoint[]>("polar", { ...viscArgs(), re: r, alphas });
        const summary = await call<PolarSummary | null>("polar_summary", { points: pts }).catch(() => null);
        setPolars((ps) => {
          const label = `${foil.name}, ${conditions(r)}`;
          const rest = ps.filter((p) => p.label !== label);
          const used = new Set(rest.map((p) => p.color));
          const color = POLAR_COLORS.find((c) => !used.has(c)) ?? POLAR_COLORS[rest.length % POLAR_COLORS.length];
          return [...rest, { label, color, pts, summary }].slice(-6);
        });
        setView("polar");
      }
      setError(null);
    } catch (e: any) {
      setError(String(e?.message ?? e));
    } finally {
      setPolarBusy(false);
    }
  };

  const exportPolarCsv = () => {
    const rows = ["polar,alpha,cl,cd,cdp,cm,xtr_upper,xtr_lower,converged"];
    for (const p of polars)
      for (const q of p.pts)
        rows.push([`"${p.label}"`, q.alpha, q.cl, q.cd, q.cdp, q.cm, q.xtrUpper, q.xtrLower, q.converged].join(","));
    download(rows.join("\n"), "polars.csv");
  };

  // ---- grafik serileri ----
  const cpSeries: Series[] = [];
  if (foil && mode === "inviscid" && inv) {
    cpSeries.push({ x: foil.x.slice(0, le + 1), y: inv.cp.slice(0, le + 1), label: t.upper });
    cpSeries.push({ x: foil.x.slice(le), y: inv.cp.slice(le), dash: "5 3", label: t.lower });
  }
  if (foil && mode === "viscous" && visc) {
    cpSeries.push({ x: foil.x, y: visc.cpInviscid, color: "var(--ink-2)", width: 1, dash: "2 3", label: t.inviscidShort });
    cpSeries.push({ x: foil.x.slice(0, le + 1), y: visc.cp.slice(0, le + 1), label: t.upper });
    cpSeries.push({ x: foil.x.slice(le), y: visc.cp.slice(le), dash: "5 3", label: t.lower });
  }
  const cpCrit = (mode === "viscous" ? visc?.cpCritical : inv?.cpCritical) ?? null;
  if (foil && cpCrit != null && cpSeries.length > 0) {
    cpSeries.push({ x: [0, 1], y: [cpCrit, cpCrit], color: "var(--test)", width: 1, dash: "6 3", label: "Cp*" });
  }
  const blSeries: Series[] = [];
  if (visc) {
    const pick = (s: ViscousResult["upper"]) => s[blQty];
    blSeries.push({ x: visc.upper.x, y: pick(visc.upper), label: t.upper });
    blSeries.push({ x: visc.lower.x, y: pick(visc.lower), dash: "5 3", label: t.lower });
    if (blQty !== "cf") blSeries.push({ x: visc.wake.x, y: pick(visc.wake), dash: "1 3", label: t.wake });
  }
  const geomSeries: Series[] = foil ? [{ x: foil.x, y: foil.y, color: "var(--ink)", width: 1.4 }] : [];
  if (foil && visc) {
    // geçiş noktaları: profilin üstünde/altında kısa dikey işaret
    for (const [xt, sgn] of [
      [visc.xtrUpper, 1],
      [visc.xtrLower, -1],
    ] as const) {
      if (xt >= 0.999) continue;
      // yüzeyin y'si: üst = düğüm 0..le, alt = le..son
      const xs = sgn > 0 ? foil.x.slice(0, le + 1) : foil.x.slice(le);
      const ys = sgn > 0 ? foil.y.slice(0, le + 1) : foil.y.slice(le);
      let ysurf = 0;
      for (let i = 0; i + 1 < xs.length; i++) {
        const [a, b] = xs[i] <= xs[i + 1] ? [i, i + 1] : [i + 1, i];
        if (xt >= xs[a] && xt <= xs[b]) {
          ysurf = ys[a] + ((xt - xs[a]) / (xs[b] - xs[a] || 1)) * (ys[b] - ys[a]);
          break;
        }
      }
      geomSeries.push({ x: [xt, xt], y: [ysurf + sgn * 0.008, ysurf + sgn * 0.04], color: "var(--test)", width: 2 });
    }
  }
  const polarPlot = (key: "alphaCl" | "cdCl" | "alphaCm" | "alphaLd") =>
    polars.map((p) => {
      const ok = p.pts.filter((q) => q.converged);
      const xs = ok.map((q) => (key === "cdCl" ? q.cd : q.alpha));
      const ys = ok.map((q) => (key === "alphaCl" || key === "cdCl" ? q.cl : key === "alphaCm" ? q.cm : q.cl / q.cd));
      return { x: xs, y: ys, color: p.color, markers: true, width: 1.3 } as Series;
    });

  // Sınır tabakası grafiği için ölçek: durma noktası civarındaki tekil
  // değerleri (ilk %1 kiriş) dışarıda bırakarak
  const blDomain = (): [number, number] | undefined => {
    if (!visc) return undefined;
    const vals: number[] = [];
    for (const s of [visc.upper, visc.lower, ...(blQty !== "cf" ? [visc.wake] : [])])
      s.x.forEach((x, i) => {
        const v = s[blQty][i];
        if (Number.isFinite(v) && Math.abs(x - Math.min(...s.x)) > 0.01) vals.push(v);
      });
    if (!vals.length) return undefined;
    let lo = Math.min(...vals);
    let hi = Math.max(...vals);
    const pad = (hi - lo) * 0.06 || 1e-6;
    return [lo - pad, hi + pad];
  };
  const unconverged = visc && !visc.converged;
  const blLabel: Record<BlQty, string> = { cf: "Cf", hk: "H", theta: "θ/c", dstar: "δ*/c", ue: "ue/V∞" };

  return (
    <div class="workspace">
      <aside class="inputs">
        <section>
          <h3>{t.airfoil}</h3>
          <div class="seg three" role="radiogroup" aria-label={t.source}>
            <button role="radio" aria-checked={source === "naca"} onClick={() => setSource("naca")}>
              NACA
            </button>
            <button role="radio" aria-checked={source === "lib"} onClick={() => setSource("lib")}>
              {t.library}
            </button>
            <label role="radio" aria-checked={source === "file"} class="filebtn">
              {t.loadFile}
              <input type="file" accept=".dat,.txt" onChange={onFile} />
            </label>
          </div>
          {source === "lib" && (
            <div class="lib">
              <label class="field">
                <span>{t.search}</span>
                <input type="search" value={libQuery} placeholder="e387, clark y, s1223…" onInput={(e) => setLibQuery(e.currentTarget.value)} />
              </label>
              <div class="field range">
                <span>{t.thickness} %</span>
                <input aria-label={t.min} inputMode="decimal" placeholder={t.min} value={libTMin} onInput={(e) => setLibTMin(e.currentTarget.value)} />
                <span class="dash">–</span>
                <input aria-label={t.max} inputMode="decimal" placeholder={t.max} value={libTMax} onInput={(e) => setLibTMax(e.currentTarget.value)} />
              </div>
              <ul class="liblist" role="listbox" aria-label={t.library}>
                {libHits.items.map((it) => (
                  <li key={it.id} role="option" aria-selected={it.id === libId} tabIndex={0} onClick={() => setLibId(it.id)} onKeyDown={(e) => e.key === "Enter" && setLibId(it.id)} title={it.title}>
                    <span class="nm">{it.id}</span>
                    <span class="tc">{num(it.t * 100, 1)}</span>
                    <span class="tt">{it.title}</span>
                  </li>
                ))}
              </ul>
              <p class="note">
                {libHits.total > libHits.items.length ? t.libShown(libHits.items.length, libHits.total) : t.libCount(libHits.total)} {t.libSource}
              </p>
            </div>
          )}
          {source === "naca" && (
            <>
              <label class="field">
                <span>{t.nacaDesignation}</span>
                <input value={designation} maxLength={5} inputMode="numeric" onInput={(e) => setDesignation(e.currentTarget.value)} />
              </label>
              <label class="field">
                <span>{t.thicknessMode}</span>
                <select value={vertical ? "v" : "p"} onChange={(e) => setVertical(e.currentTarget.value === "v")}>
                  <option value="p">{t.thicknessPerp}</option>
                  <option value="v">{t.thicknessVert}</option>
                </select>
              </label>
              <label class="check">
                <input type="checkbox" checked={closedTe} onChange={(e) => setClosedTe(e.currentTarget.checked)} />
                {t.closedTe}
              </label>
            </>
          )}
          <label class="field">
            <span>{t.panels}</span>
            <input type="number" min={40} max={400} step={10} value={panels} onChange={(e) => setPanels(Number(e.currentTarget.value) || 160)} />
          </label>
          {foil && (
            <>
              <dl class="readout three">
                <dt>{t.thickness}</dt>
                <dd>{pct(foil.maxThickness)}</dd>
                <dd class="at">x {num(foil.maxThicknessX * 100, 1)} %</dd>
                <dt>{t.camber}</dt>
                <dd>{pct(foil.maxCamber)}</dd>
                <dd class="at">{Math.abs(foil.maxCamber) < 1e-5 ? "—" : `x ${num(foil.maxCamberX * 100, 1)} %`}</dd>
                <dt>{t.teGap}</dt>
                <dd>{pct(foil.teGap)}</dd>
                <dd class="at" />
              </dl>
              <details class="edit" open={editActive}>
                <summary>{t.editGeometry}</summary>
                <div class="grid2f">
                  <label class="field">
                    <span>{t.thickness} %</span>
                    <input inputMode="decimal" placeholder={baseFoil ? num(baseFoil.maxThickness * 100, 2) : ""} value={editT} onInput={(e) => setEditT(e.currentTarget.value)} />
                  </label>
                  <label class="field">
                    <span>{t.camber} %</span>
                    <input inputMode="decimal" placeholder={baseFoil ? num(baseFoil.maxCamber * 100, 2) : ""} value={editM} onInput={(e) => setEditM(e.currentTarget.value)} />
                  </label>
                  <label class="field">
                    <span>{t.flapAngle}</span>
                    <input inputMode="decimal" placeholder="0" value={flapDeg} onInput={(e) => setFlapDeg(e.currentTarget.value)} />
                  </label>
                  <label class="field">
                    <span>{t.hingeX}</span>
                    <input inputMode="decimal" value={hingeX} onInput={(e) => setHingeX(e.currentTarget.value)} />
                  </label>
                </div>
                {editActive && (
                  <button class="plain" onClick={() => (setEditT(""), setEditM(""), setFlapDeg(""))}>
                    {t.resetEdit}
                  </button>
                )}
              </details>
              <button class="plain" onClick={exportDat}>
                {t.exportDat}
              </button>
              <details class="edit">
                <summary>{t.exportDxf}</summary>
                <Num label={t.dxfChord} unit="mm" value={cadChord} set={setCadChord} />
                <div class="btnrow">
                  <button class="plain" onClick={() => void exportCad("dxf")}>
                    {t.exportDxf}
                  </button>
                  <button class="plain" onClick={() => void exportCad("xyz")}>
                    {t.exportXyz}
                  </button>
                </div>
                <p class="note">{t.dxfNote}</p>
              </details>
            </>
          )}
        </section>

        <section>
          <h3>{t.analysis}</h3>
          <div class="seg" role="radiogroup" aria-label={t.analysis}>
            <button role="radio" aria-checked={mode === "inviscid"} onClick={() => setMode("inviscid")}>
              {t.inviscidShortCap}
            </button>
            <button role="radio" aria-checked={mode === "viscous"} onClick={() => setMode("viscous")}>
              {t.viscous}
            </button>
          </div>
          <label class="field">
            <span>{t.alpha}</span>
            <input type="number" step={0.5} value={alpha} onInput={(e) => setAlpha(Number(e.currentTarget.value))} />
          </label>
          <label class="field">
            <span>{t.machNumber}</span>
            <input inputMode="decimal" value={machText} class={machValid ? "" : "invalid"} onInput={(e) => setMachText(e.currentTarget.value)} />
            <small class="hint">{machValid ? (mach > 0 ? t.machNote : t.incompressible) : t.machRange}</small>
          </label>
          {mode === "viscous" && (
            <>
              <label class="field">
                <span>{t.reynolds}</span>
                <input value={reText} class={reValid ? "" : "invalid"} onInput={(e) => setReText(e.currentTarget.value)} />
                <small class="hint">{!reValid ? t.reRange : reList.length > 1 ? t.reListHint(reList.length) : fmtRe(re)}</small>
              </label>
              <button class="link" onClick={() => setShowReCalc((v) => !v)}>
                {t.reFromFlight}
              </button>
              {showReCalc && (
                <div class="subpanel">
                  <label class="field">
                    <span>{t.chord} [m]</span>
                    <input type="number" step={0.01} value={chord} onInput={(e) => setChord(Number(e.currentTarget.value))} />
                  </label>
                  <label class="field">
                    <span>{t.speed} [m/s]</span>
                    <input type="number" step={0.5} value={speed} onInput={(e) => setSpeed(Number(e.currentTarget.value))} />
                  </label>
                  <label class="field">
                    <span>{t.altitude} [m]</span>
                    <input type="number" step={100} value={altitude} onInput={(e) => setAltitude(Number(e.currentTarget.value))} />
                  </label>
                  <p class="note">
                    Re = {reCalc ? fmtRe(reCalc) : "—"}, M = {machCalc != null ? num(machCalc, 3) : "—"} ({t.isaNote})
                  </p>
                  <button
                    class="plain"
                    disabled={!reCalc}
                    onClick={() => {
                      if (!reCalc) return;
                      setReText(String(Math.round(reCalc)));
                      if (machCalc != null) setMachText(machCalc < 0.1 ? "0" : machCalc.toFixed(3));
                    }}
                  >
                    {t.useThisRe}
                  </button>
                </div>
              )}
              <label class="field">
                <span>Ncrit</span>
                <input type="number" step={0.5} min={0.5} max={20} value={ncrit} onInput={(e) => setNcrit(Number(e.currentTarget.value) || 9)} />
              </label>
              <p class="group-label">{t.forcedTransition}</p>
              <div class="row2">
                <label class="field">
                  <span>{t.xtrUpper}</span>
                  <input type="number" step={0.05} min={0} max={1} value={xtrU} onInput={(e) => setXtrU(Number(e.currentTarget.value))} />
                </label>
                <label class="field">
                  <span>{t.xtrLower}</span>
                  <input type="number" step={0.05} min={0} max={1} value={xtrL} onInput={(e) => setXtrL(Number(e.currentTarget.value))} />
                </label>
              </div>
              <label class="field">
                <span>{t.frictionModel}</span>
                <select value={xfoilMode ? "x" : "c"} onChange={(e) => setXfoilMode(e.currentTarget.value === "x")}>
                  <option value="c">{t.modelCalibrated}</option>
                  <option value="x">{t.modelXfoil}</option>
                </select>
              </label>
            </>
          )}
        </section>

        {foil && (inv || visc) && (
          <section aria-live="polite">
            <p class="result-head">
              {foil.name}, α = {num(alpha, 2)}°{mode === "viscous" ? `, ${conditions()}` : `, ${t.inviscidShort}`}
              {busy && `. ${t.computing}`}
            </p>
            {mode === "inviscid" && inv && (
              <dl class="readout big">
                <dt>Cl</dt>
                <dd>{num(inv.cl, 4)}</dd>
                <dt>
                  Cm <small>c/4</small>
                </dt>
                <dd>{num(inv.cm, 4)}</dd>
              </dl>
            )}
            {mode === "viscous" && visc && (
              <>
                {unconverged && <p class="error">{t.notConverged}</p>}
                <dl class={`readout big${unconverged ? " stale" : ""}`}>
                  <dt>Cl</dt>
                  <dd>{num(visc.cl, 4)}</dd>
                  <dt>Cd</dt>
                  <dd>{num(visc.cd, 5)}</dd>
                  <dt>
                    Cm <small>c/4</small>
                  </dt>
                  <dd>{num(visc.cm, 4)}</dd>
                  <dt>Cl/Cd</dt>
                  <dd>{num(visc.cl / visc.cd, 1)}</dd>
                </dl>
                <dl class="readout">
                  <dt>{t.cdFriction}</dt>
                  <dd>{num(visc.cdf, 5)}</dd>
                  <dt>{t.cdPressure}</dt>
                  <dd>{num(visc.cdp, 5)}</dd>
                  <dt>{t.xtrUpperRes}</dt>
                  <dd>{num(visc.xtrUpper, 3)}</dd>
                  <dt>{t.xtrLowerRes}</dt>
                  <dd>{num(visc.xtrLower, 3)}</dd>
                </dl>
              </>
            )}
          </section>
        )}

        {mode === "viscous" && (
          <section>
            <h3>{t.polar}</h3>
            <div class="row3">
              <label class="field">
                <span>α {t.from}</span>
                <input type="number" step={1} value={aFrom} onInput={(e) => setAFrom(Number(e.currentTarget.value))} />
              </label>
              <label class="field">
                <span>α {t.to}</span>
                <input type="number" step={1} value={aTo} onInput={(e) => setATo(Number(e.currentTarget.value))} />
              </label>
              <label class="field">
                <span>{t.step}</span>
                <input type="number" step={0.25} min={0.1} value={aStep} onInput={(e) => setAStep(Number(e.currentTarget.value))} />
              </label>
            </div>
            <button class="primary" disabled={polarBusy || !reValid || !foil} onClick={runPolar}>
              {polarBusy ? t.computing : t.computePolar}
            </button>
          </section>
        )}
        {error && <p class="error">{error}</p>}
      </aside>

      <div class="plots">
        <div class="seg view-tabs" role="tablist">
          <button role="tab" aria-selected={view === "point"} aria-checked={view === "point"} onClick={() => setView("point")}>
            {t.operatingPoint}
          </button>
          <button role="tab" aria-selected={view === "polar"} aria-checked={view === "polar"} onClick={() => setView("polar")}>
            {t.polar} {polars.length > 0 && `(${polars.length})`}
          </button>
        </div>

        {view === "point" && foil && (
          <>
            <Plot title={`${foil.name}: ${t.geometry.toLowerCase()}`} height={200} equalAspect xLabel="x/c" yLabel="y/c" series={geomSeries} />
            {(visc?.supersonic || inv?.supersonic) && <p class="error">{t.supersonicWarning}</p>}
            {cpSeries.length > 0 && (
              <Plot
                title={`${foil.name}: Cp, α = ${num(alpha, 2)}°, ${mode === "viscous" ? conditions() : t.inviscidShort + (mach > 0 ? `, M = ${num(mach, 2)}` : "")}`}
                height={320}
                invertY
                xLabel="x/c"
                yLabel="Cp"
                series={cpSeries}
              />
            )}
            {mode === "viscous" && visc && (
              <>
                <div class="seg bl-tabs" role="radiogroup" aria-label={t.boundaryLayer}>
                  {(Object.keys(blLabel) as BlQty[]).map((q) => (
                    <button key={q} role="radio" aria-checked={blQty === q} onClick={() => setBlQty(q)}>
                      {blLabel[q]}
                    </button>
                  ))}
                </div>
                <Plot
                  title={`${foil.name}: ${t.boundaryLayer} ${blLabel[blQty]}, α = ${num(alpha, 2)}°, ${conditions()}`}
                  height={260}
                  xLabel="x/c"
                  yLabel={blLabel[blQty]}
                  yDomain={blDomain()}
                  series={blSeries}
                />
              </>
            )}
          </>
        )}

        {view === "polar" && (
          <>
            {polars.length === 0 ? (
              <p class="note">{t.polarEmpty}</p>
            ) : (
              <>
                <ul class="polar-list">
                  {polars.map((p) => (
                    <li key={p.label}>
                      <span class="swatch" style={{ background: p.color }} />
                      {p.label}
                      {p.pts.some((q) => !q.converged) && <small> ({p.pts.filter((q) => !q.converged).length} {t.unconvergedPts})</small>}
                      <button class="link" onClick={() => setPolars((ps) => ps.filter((q) => q.label !== p.label))}>
                        {t.remove}
                      </button>
                    </li>
                  ))}
                </ul>
                <button class="plain" onClick={exportPolarCsv}>
                  {t.exportCsv}
                </button>
                <table class="summary">
                  <thead>
                    <tr>
                      <th />
                      <th>Cl max (α)</th>
                      <th>Cd min (Cl)</th>
                      <th>Cl/Cd max (α)</th>
                      <th>dCl/dα [1/°]</th>
                      <th>α₀ [°]</th>
                      <th>Cm₀</th>
                    </tr>
                  </thead>
                  <tbody>
                    {polars.map((p) => {
                      const s = p.summary;
                      const opt = (v: number | null | undefined, d: number) => (v == null ? "—" : num(v, d));
                      return (
                        <tr key={p.label}>
                          <td><span class="swatch" style={{ background: p.color }} /></td>
                          {s ? (
                            <>
                              <td>
                                {num(s.clMax, 3)} ({num(s.alphaClMax, 1)}°){!s.stallInRange && <span class="warn" title={t.stallNotReached}> *</span>}
                              </td>
                              <td>{num(s.cdMin, 5)} ({num(s.clAtCdMin, 2)})</td>
                              <td>{num(s.ldMax, 1)} ({num(s.alphaLdMax, 1)}°)</td>
                              <td>{opt(s.liftSlope, 4)}</td>
                              <td>{opt(s.alphaZeroLift, 2)}</td>
                              <td>{opt(s.cm0, 4)}</td>
                            </>
                          ) : (
                            <td colSpan={6}>—</td>
                          )}
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
                {polars.some((p) => p.summary && !p.summary.stallInRange) && <p class="note">* {t.stallNotReached}</p>}
                <div class="grid2">
                  <Plot title="Cl – α" height={260} xLabel="α [°]" yLabel="Cl" series={polarPlot("alphaCl")} />
                  <Plot title="Cl – Cd" height={260} xLabel="Cd" yLabel="Cl" series={polarPlot("cdCl")} />
                  <Plot title="Cm – α" height={260} xLabel="α [°]" yLabel="Cm" series={polarPlot("alphaCm")} />
                  <Plot title="Cl/Cd – α" height={260} xLabel="α [°]" yLabel="Cl/Cd" series={polarPlot("alphaLd")} />
                </div>
              </>
            )}
          </>
        )}
      </div>
    </div>
  );
}
