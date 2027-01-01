// Performans: uçağın sürükleme poları + itki sistemi → hız zarfı, tırmanma, süre, kalkış.
import { useSummary } from "./summary";
import { Bands, SolveError } from "./notice";
import { call } from "./api";
import { Strings } from "./i18n";
import { fieldValue, useDocVersion, useField } from "./project";
import { Plot } from "./plot";
import { Num, useQ } from "./unitsys";
import { saveText } from "./files";
import { PlaneResult, planeRequest } from "./plane";
import { useSolve } from "./useSolve";
import { BatteryInfo, batteryArgs, clock, driveArgs, envArgs, EnvInputs, grams, n, need, OpPoint, Warnings } from "./drive";

interface Pair {
  v: number;
  value: number;
}
interface PerfRes {
  points: { v: number; cl: number; drag: number; tMax: number; climb: number; power: number | null; time: number | null; range: number | null; ld: number; throttle: number | null; etaProp: number | null; etaMotor: number | null }[];
  vStall: number;
  vMax: number | null;
  vMin: number | null;
  bestClimb: Pair | null;
  bestTime: Pair | null;
  bestRange: Pair | null;
  ldMax: Pair;
  staticThrust: number;
  tw: number;
  takeoff: { distance: number; time: number; v: number } | null;
  handLaunch: { ok: boolean; vNeeded: number; excess: number } | null;
  ceiling: number | null;
  vn: { vs: number; va: number; vc: number; vd: number; nPos: number; nNeg: number; gust: number };
  turn: { v: number; radius: number; rate: number; n: number };
  full: OpPoint;
  warnings: string[];
  battery: BatteryInfo;
  wingLoading: number;
}

export const DEFAULT_AERO = { source: "aircraft", area: "0.4", span: "1.8", cd0: "0.03", e: "0.8", clMax: "" };
export interface Aero {
  mass: number;
  area: number;
  span: number;
  clMax: number;
  polar?: [number, number][];
  cd0?: number;
  e?: number;
  clAlpha: number;
}
// Performans ve Görev aynı uçağı çözer: süren istek de paylaşılır
let memo: { key: string; res: Promise<PlaneResult> } | null = null;

/** Uçak sekmesindeki geometriden (viskoz polarla) ya da elle girilen değerlerden */
export async function aeroArgs(): Promise<Aero> {
  const a = fieldValue("perf.aero", DEFAULT_AERO);
  const mass = need(fieldValue("plane.massText", "1.5"));
  if (a.source === "manual") {
    return { mass, area: need(a.area), span: need(a.span), clMax: need(a.clMax || "1.2"), cd0: need(a.cd0), e: need(a.e), clAlpha: 4.8 };
  }
  const alphas = Array.from({ length: 19 }, (_, i) => i - 4);
  const req = { ...planeRequest(), viscous: true, flowLines: 0, spanAlpha: 0, beta: 0, altitude: envArgs().altitude, alphas, mass: undefined };
  const key = JSON.stringify(req);
  if (memo?.key !== key) {
    const own = { key, res: call<PlaneResult>("plane_solve", req) };
    own.res.catch(() => memo === own && (memo = null));
    memo = own;
  }
  const r = await memo.res;
  const clMax = a.clMax.trim() ? need(a.clMax) : (r.clMax?.cl ?? 1.2);
  // Geçersiz CL max'ı çekirdek bildirir; polar boşalırsa ileti başka alanı suçlar
  const top = clMax >= 0.1 ? clMax * 1.02 : Infinity;
  const polar = r.points.filter((p) => p.cd != null && p.cl <= top && p.cl > -0.3).map((p) => [p.cl, p.cd as number] as [number, number]);
  return { mass, area: r.reference.area, span: r.reference.span, clMax, polar, clAlpha: r.stability.clAlpha };
}

export function AeroInputs({ t }: { t: Strings }) {
  const [a, setA] = useField("perf.aero", DEFAULT_AERO);
  const [mass, setMass] = useField("plane.massText", "1.5");
  return (
    <section>
      <h3>{t.navPlane}</h3>
      <Num label={t.takeoffMass} q="mass" value={mass} set={setMass} />
      <label class="field">
        <span>{t.aeroSource}</span>
        <select value={a.source} onChange={(e) => setA({ ...a, source: e.currentTarget.value })}>
          <option value="aircraft">{t.aeroFromPlane}</option>
          <option value="manual">{t.aeroManual}</option>
        </select>
      </label>
      <div class="grid2f">
        {a.source === "manual" && (
          <>
            <Num label={t.wingArea} q="area" value={a.area} set={(v) => setA({ ...a, area: v })} />
            <Num label={t.span} q="len" value={a.span} set={(v) => setA({ ...a, span: v })} />
            <Num label="CD0" value={a.cd0} set={(v) => setA({ ...a, cd0: v })} />
            <Num label={t.oswald} value={a.e} set={(v) => setA({ ...a, e: v })} />
          </>
        )}
        <Num label="CL max" value={a.clMax} optional placeholder={a.source === "manual" ? "1.2" : t.auto} set={(v) => setA({ ...a, clMax: v })} />
      </div>
      <p class="note">{a.source === "manual" ? t.aeroManualNote : t.aeroPlaneNote}</p>
    </section>
  );
}

const DEF = { mu: "0.04", head: "0", hand: "", nPos: "3.8", nNeg: "1.5", gust: "7.62", bank: "45" };

export function PerformanceWorkspace({ t, active }: { t: Strings; active: boolean }) {
  const ver = useDocVersion();
  const q = useQ();
  const [o, setO] = useField("perf.opts", DEF);
  const { res, error, stale, busy } = useSolve<PerfRes>(
    t,
    "performance",
    async () => ({ aircraft: await aeroArgs(), drive: driveArgs("fwd"), battery: batteryArgs(), env: envArgs(), mu: need(o.mu), headwind: need(o.head), handLaunch: o.hand.trim() ? need(o.hand) : 0, nPos: need(o.nPos), nNeg: need(o.nNeg), gust: need(o.gust), bank: need(o.bank) }),
    [ver],
    active,
  );
  const p = res?.points ?? [];
  const V = p.map((x) => q.v("speed", x.v));
  const xl = `V [${q.u("speed")}]`;
  const vn = res?.vn;
  // V–n: stall eğrileri + yapısal sınırlar + sert rüzgâr çizgileri
  const stall = (nmax: number, s: number) => {
    const x: number[] = [];
    const y: number[] = [];
    for (let k = 0; k <= 30; k++) {
      const v = (vn!.vs * Math.sqrt(nmax) * k) / 30;
      x.push(q.v("speed", v));
      y.push(s * (v / vn!.vs) ** 2);
    }
    return { x: [...x, q.v("speed", vn!.vd)], y: [...y, s * nmax] };
  };
  const csv = () => {
    const l = ["speed_m/s,CL,drag_N,max_thrust_N,climb_m/s,battery_W,time_s,range_m,L/D,throttle,prop_eta,motor_eta"];
    for (const x of p) l.push([x.v, x.cl, x.drag, x.tMax, x.climb, x.power ?? "", x.time ?? "", x.range ?? "", x.ld, x.throttle ?? "", x.etaProp ?? "", x.etaMotor ?? ""].join(","));
    void saveText(l.join("\n"), "performance.csv", "text/csv");
  };
  const O = (k: keyof typeof DEF, label: string, extra: object = {}) => <Num label={label} value={o[k]} set={(v) => setO({ ...o, [k]: v })} {...extra} />;
  useSummary("navPerformance", active, !busy && (res != null || error != null), error || !res ? t.sumError : res.vMax == null ? t.sumLimit : `${n(q.v("speed", res.vStall), 1)}–${q.f("speed", res.vMax, 1)}`, error != null || res?.vMax == null, ver);
  return (
    <div class="workspace">
      <aside class="inputs wide">
        <AeroInputs t={t} />
        <EnvInputs t={t} />
        <section>
          <h3>{t.takeoffAndLoads}</h3>
          <div class="grid2f">
            {O("mu", t.friction)}
            {O("head", t.headwind, { q: "speed" })}
            {O("hand", t.handSpeed, { q: "speed", optional: true, placeholder: t.optional })}
            {O("bank", `${t.bankAngle} [°]`)}
            {O("nPos", t.nPos)}
            {O("nNeg", t.nNeg)}
            {O("gust", t.gustSpeed, { q: "speed" })}
          </div>
          <p class="note">{t.perfNote}</p>
        </section>
      </aside>
      <div class={stale ? "plots stale" : "plots"}>
        {error && (
          <SolveError t={t} error={error} stale={stale} />
        )}
        {busy && <p class="note">{t.computingPolars}</p>}
        {res && (
          <>
            <dl class="readout big four">
              <dt>{t.stallSpeed}</dt>
              <dd>{q.f("speed", res.vStall, 1)}</dd>
              <dt>{t.maxSpeed}</dt>
              <dd>{q.f("speed", res.vMax, 1)}</dd>
              <dt>{t.maxClimb}</dt>
              <dd>{q.f("climb", res.bestClimb?.value, q.u("climb") === "m/s" ? 1 : 0)}</dd>
              <dt>{t.longestTime}</dt>
              <dd>{clock(res.bestTime?.value)}</dd>
            </dl>
            <Bands t={t} untested={t.bandPerf} />
            <Warnings t={t} list={res.warnings} />
            <div class="grid2">
              <dl class="readout">
                <dt>{t.bestTimeSpeed}</dt>
                <dd>{q.f("speed", res.bestTime?.v, 1)}</dd>
                <dt>{t.bestRangeSpeed}</dt>
                <dd>
                  {q.f("speed", res.bestRange?.v, 1)}, {q.f("dist", (res.bestRange?.value ?? NaN) / 1000, 1)}
                </dd>
                <dt>{t.bestClimbSpeed}</dt>
                <dd>{q.f("speed", res.bestClimb?.v, 1)}</dd>
                <dt>(L/D) max</dt>
                <dd>
                  {n(res.ldMax.value, 1)}, {q.f("speed", res.ldMax.v, 1)}
                </dd>
                <dt>
                  {t.ceiling} {q.f("climb", 0.5, q.u("climb") === "m/s" ? 1 : 0)}
                </dt>
                <dd>{res.ceiling != null && res.ceiling >= 10999 ? `> ${q.f("alt", 11000, 0)}` : q.f("alt", res.ceiling, 0)}</dd>
              </dl>
              <dl class="readout">
                <dt>{t.staticThrust}</dt>
                <dd>
                  {q.f("gram", grams(res.staticThrust), 0)} (T/W {n(res.tw, 2)})
                </dd>
                <dt>{t.groundRoll}</dt>
                <dd>{res.takeoff ? `${q.f("alt", res.takeoff.distance, 1)}, ${n(res.takeoff.time, 1)} s` : t.noTakeoff}</dd>
                <dt>{t.wingLoading}</dt>
                <dd>{q.f("wingload", res.wingLoading * 10, q.u("wingload") === "g/dm²" ? 0 : 1)}</dd>
                <dt>
                  {t.turnRadius} ({n(res.turn.n, 2)} g)
                </dt>
                <dd>
                  {q.f("alt", res.turn.radius, 1)}, {q.f("speed", res.turn.v, 1)}
                </dd>
              </dl>
            </div>
            {res.handLaunch && <p class={res.handLaunch.ok ? "note" : "error"}>{(res.handLaunch.ok ? t.handOk : t.handBad).replace("{v}", q.f("speed", res.handLaunch.vNeeded, 1))}</p>}
            <div class="grid2">
              <Plot title={t.thrustDrag} height={250} xLabel={xl} yLabel={`[${q.u("force")}]`} series={[{ x: V, y: p.map((x) => q.v("force", x.drag)), label: t.dragForce }, { x: V, y: p.map((x) => q.v("force", x.tMax)), color: "var(--test)", label: t.maxThrust }]} />
              <Plot title={t.climbVsSpeed} height={250} xLabel={xl} yLabel={`[${q.u("climb")}]`} series={[{ x: V, y: p.map((x) => q.v("climb", x.climb)) }]} />
              <Plot title={t.powerVsSpeed} height={250} xLabel={xl} yLabel="P [W]" series={[{ x: V, y: p.map((x) => x.power ?? NaN) }]} />
              <Plot title={t.timeVsSpeed} height={250} xLabel={xl} yLabel="t [min]" series={[{ x: V, y: p.map((x) => (x.time ?? NaN) / 60) }]} />
              <Plot title={t.rangeVsSpeed} height={250} xLabel={xl} yLabel={`R [${q.u("dist")}]`} series={[{ x: V, y: p.map((x) => q.v("dist", (x.range ?? NaN) / 1000)) }]} />
              {vn && (
                <Plot
                  title={t.vnDiagram}
                  height={250}
                  xLabel={xl}
                  yLabel="n"
                  series={[
                    stall(vn.nPos, 1),
                    ...(vn.nNeg > 0 ? [stall(vn.nNeg, -1)] : []),
                    { x: [q.v("speed", vn.vd), q.v("speed", vn.vd)], y: [-vn.nNeg, vn.nPos] },
                    { x: [0, q.v("speed", vn.vc)], y: [1, 1 + vn.gust], color: "var(--test)", dash: "5 4", label: t.gustLine },
                    { x: [0, q.v("speed", vn.vc)], y: [1, 1 - vn.gust], color: "var(--test)", dash: "5 4" },
                  ]}
                />
              )}
            </div>
            <p class="note">{t.perfAccuracy}</p>
            <div class="btnrow">
              <button class="plain" onClick={csv}>
                {t.exportTable}
              </button>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
