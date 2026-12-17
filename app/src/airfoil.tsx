// Profil çalışma alanı: geometri tanımı + viskoz olmayan analiz.
import { useEffect, useMemo, useState } from "preact/hooks";
import { AirfoilData, InviscidResult, call } from "./api";
import { Plot } from "./plot";
import { Strings } from "./i18n";

// Tipografik eksi işareti (U+2212)
const num = (v: number, d: number) => v.toFixed(d).replace("-", "\u2212");
const pct = (v: number) => `${num(v * 100, 2)} %`;

export function AirfoilWorkspace({ t }: { t: Strings }) {
  const [designation, setDesignation] = useState("2412");
  const [vertical, setVertical] = useState(false);
  const [closedTe, setClosedTe] = useState(false);
  const [panels, setPanels] = useState(160);
  const [fileText, setFileText] = useState<string | null>(null);
  const [foil, setFoil] = useState<AirfoilData | null>(null);
  const [alpha, setAlpha] = useState(4);
  const [result, setResult] = useState<InviscidResult | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Geometri
  useEffect(() => {
    const req = fileText
      ? call<AirfoilData>("load_dat", { text: fileText, panels })
      : call<AirfoilData>("naca", { designation, verticalThickness: vertical, closedTe, panels });
    req.then((f) => (setFoil(f), setError(null))).catch((e) => setError(String(e.message ?? e)));
  }, [designation, vertical, closedTe, panels, fileText]);

  // Analiz
  useEffect(() => {
    if (!foil || !Number.isFinite(alpha)) return;
    call<InviscidResult[]>("inviscid", { x: foil.x, y: foil.y, alphas: [alpha] })
      .then((r) => (setResult(r[0]), setError(null)))
      .catch((e) => setError(String(e.message ?? e)));
  }, [foil, alpha]);

  const le = useMemo(() => (foil ? foil.x.indexOf(Math.min(...foil.x)) : 0), [foil]);

  const onFile = async (e: Event) => {
    const f = (e.currentTarget as HTMLInputElement).files?.[0];
    if (f) setFileText(await f.text());
  };

  const exportDat = async () => {
    if (!foil) return;
    const text = await call<string>("export_dat", { name: foil.name, x: foil.x, y: foil.y });
    const a = document.createElement("a");
    a.href = URL.createObjectURL(new Blob([text], { type: "text/plain" }));
    a.download = `${foil.name.replace(/[^A-Za-z0-9_-]+/g, "_")}.dat`;
    a.click();
    URL.revokeObjectURL(a.href);
  };

  return (
    <div class="workspace">
      <aside class="inputs">
        <section>
          <h3>{t.airfoil}</h3>
          <div class="seg" role="radiogroup" aria-label={t.source}>
            <button role="radio" aria-checked={!fileText} onClick={() => setFileText(null)}>
              NACA
            </button>
            <label role="radio" aria-checked={!!fileText} class="filebtn">
              {t.loadFile}
              <input type="file" accept=".dat,.txt" onChange={onFile} />
            </label>
          </div>
          {!fileText && (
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
            <input type="number" min={20} max={1000} step={10} value={panels} onChange={(e) => setPanels(Number(e.currentTarget.value) || 160)} />
          </label>
        </section>

        {foil && (
          <section>
            <h3>{t.geometry}</h3>
            <dl class="readout">
              <dt>{t.thickness}</dt>
              <dd>
                {pct(foil.maxThickness)} <small>@ {pct(foil.maxThicknessX)}</small>
              </dd>
              <dt>{t.camber}</dt>
              <dd>
                {pct(foil.maxCamber)} <small>@ {pct(foil.maxCamberX)}</small>
              </dd>
              <dt>{t.teGap}</dt>
              <dd>{pct(foil.teGap)}</dd>
            </dl>
            <button class="plain" onClick={exportDat}>
              {t.exportDat}
            </button>
          </section>
        )}

        <section>
          <h3>{t.analysisInviscid}</h3>
          <label class="field">
            <span>{t.alpha}</span>
            <input type="number" step={0.5} value={alpha} onInput={(e) => setAlpha(Number(e.currentTarget.value))} />
          </label>
          {result && foil && (
            <p class="result-head">
              {foil.name}, α = {num(result.alpha, 2)}°
            </p>
          )}
          {result && (
            <dl class="readout big">
              <dt>
                C<sub>l</sub>
              </dt>
              <dd>{num(result.cl, 4)}</dd>
              <dt>
                C<sub>m</sub> <small>c/4</small>
              </dt>
              <dd>{num(result.cm, 4)}</dd>
            </dl>
          )}
          <p class="note">{t.inviscidNote}</p>
        </section>
        {error && <p class="error">{error}</p>}
      </aside>

      <div class="plots">
        {foil && (
          <Plot
            title={`${foil.name}: ${t.geometry.toLowerCase()}`}
            height={220}
            equalAspect
            xLabel="x/c"
            yLabel="y/c"
            series={[{ x: foil.x, y: foil.y, color: "var(--ink)", width: 1.4 }]}
          />
        )}
        {foil && result && (
          <Plot
            title={`${foil.name}: Cp, α = ${num(result.alpha, 2)}°, ${t.inviscidShort}`}
            height={360}
            invertY
            xLabel="x/c"
            yLabel="Cp"
            series={[
              { x: foil.x.slice(0, le + 1), y: result.cp.slice(0, le + 1), label: t.upper },
              { x: foil.x.slice(le), y: result.cp.slice(le), dash: "5 3", label: t.lower },
            ]}
          />
        )}
      </div>
    </div>
  );
}
