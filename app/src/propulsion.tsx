// İtki sekmesi: tek motor–pervane hattı, gaz tablosu, hıza göre itki, pervane eğrileri.
import { useSummary } from "./summary";
import { Bands, SolveError } from "./notice";
import { Strings } from "./i18n";
import { useDocVersion, useField } from "./project";
import { Plot, Series } from "./plot";
import { Num, useQ } from "./unitsys";
import { saveText } from "./files";
import { useSolve } from "./useSolve";
import { BatteryInfo, BatteryInputs, batteryArgs, clock, driveArgs, DriveInputs, EnvInputs, envArgs, grams, n, need, OpPoint, ThrottleTable, Warnings } from "./drive";

interface Train {
  full: OpPoint;
  table: OpPoint[];
  speeds: { v: number; thrust: number; eta: number; power: number; rpm: number; etaTotal: number }[];
  warnings: string[];
  battery: BatteryInfo;
  escR: number;
  timeFull: number | null;
}
interface PropRes {
  curves: { rpm: number; points: { j: number; ct: number; cp: number; eta: number; stalled: number }[] }[];
  geometry: [number, number, number][];
  source: "table" | "calibrated" | "geometry" | "measured" | "generic";
}
const COL = ["var(--data)", "var(--test)", "var(--ink-2)"];

export function PropulsionWorkspace({ t, active }: { t: Strings; active: boolean }) {
  const ver = useDocVersion();
  const q = useQ();
  const [speed, setSpeed] = useField("fwd.speed", "0");
  const [vMax, setVMax] = useField("fwd.vMax", "35");
  const { res, error, stale, busy } = useSolve<Train>(t, "powertrain", () => ({ drive: driveArgs("fwd"), battery: batteryArgs(), env: envArgs(), speed: need(speed), vMax: need(vMax) }), [ver], active);
  const top = res ? Math.max(1000, Math.round(res.full.rpm / 500) * 500) : 0;
  const prop = useSolve<PropRes>(t, "prop", () => ({ prop: driveArgs("fwd").prop, altitude: envArgs().altitude, rpms: [Math.round(top * 0.5), Math.round(top * 0.75), top] }), [ver, top], active && top > 0);
  const tb = res?.table ?? [];
  const curve = (k: "ct" | "cp" | "eta"): Series[] => (prop.res?.curves ?? []).map((c, i) => ({ x: c.points.map((p) => p.j), y: c.points.map((p) => (k === "eta" && p.ct <= 0 ? NaN : p[k])), color: COL[i], label: `${c.rpm} rpm` }));
  const csv = () => {
    if (!res) return;
    const l = ["throttle,rpm,thrust_N,motor_A,motor_V,elec_W,shaft_W,battery_W,battery_V,motor_eta,prop_eta,motor_C"];
    for (const r of tb) l.push([r.throttle, r.rpm, r.thrust, r.iMotor, r.vMotor, r.pElec, r.pShaft, r.pBattTotal, r.vBatt, r.etaMotor, r.prop.eta, r.motorTemp].join(","));
    l.push("", "speed_m/s,max_thrust_N,prop_eta,battery_W,rpm");
    for (const r of res.speeds) l.push([r.v, r.thrust, r.eta, r.power, r.rpm].join(","));
    void saveText(l.join("\n"), "propulsion.csv", "text/csv");
  };
  const limit = res?.warnings.some((w) => !/near|marginal|cutoff|hot/.test(w));
  useSummary("navPropulsion", active, !busy && (res != null || error != null), error || !res ? t.sumError : limit ? t.sumLimit : `${q.f("gram", grams(res.full.thrustTotal), 0)}, ${n(res.full.iMotor, 0)} A`, error != null || !!limit, ver);
  return (
    <div class="workspace">
      <aside class="inputs wide">
        <DriveInputs t={t} side="fwd" countLabel={t.motorCount} />
        <BatteryInputs t={t} />
        <EnvInputs t={t} />
        <section>
          <h3>{t.wingAnalysis}</h3>
          <div class="grid2f">
            <Num label={t.tableSpeed} q="speed" value={speed} set={setSpeed} />
            <Num label={t.maxSpeedPlot} q="speed" value={vMax} set={setVMax} />
          </div>
          <p class="note">{t.propulsionNote}</p>
        </section>
      </aside>
      <div class={stale ? "plots stale" : "plots"}>
        {error && (
          <SolveError t={t} error={error} stale={stale} />
        )}
        {busy && <p class="note">{t.computing}</p>}
        {res && (
          <>
            <h3>{t.fullStatic}</h3>
            <dl class="readout big four">
              <dt>{t.thrust}</dt>
              <dd>{q.f("gram", grams(res.full.thrustTotal), 0)}</dd>
              <dt>{t.motorCurrent}</dt>
              <dd>{n(res.full.iMotor)} A</dd>
              <dt>{t.batteryPower}</dt>
              <dd>{n(res.full.pBattTotal, 0)} W</dd>
              <dt>{t.rpm}</dt>
              <dd>{n(res.full.rpm, 0)}</dd>
            </dl>
            {prop.res && <Bands t={t} items={[t[`band_${prop.res.source}`], t.bandTemp]} />}
            <p class="note">
              {q.f("force", res.full.thrustTotal, 2)}. {t.motorEff} {n(res.full.etaMotor * 100, 0)} %. {t.batteryVoltage} {n(res.full.vBatt, 1)} V. {t.motorTemp} ≈ {q.f("temp", res.full.motorTemp, 0)} (±{q.u("temp") === "°C" ? "20 °C" : "36 °F"}). {t.fullTime} {clock(res.timeFull)}. {t.batteryEnergy} {n(res.battery.energy, 0)} Wh.
            </p>
            {res.full.prop.stalled > 0.3 && <p class="note">{t.propStalled}</p>}
            <Warnings t={t} list={res.warnings} />
            {prop.res && <p class="note">{t[`src_${prop.res.source}`]}</p>}
            <div class="grid2">
              <Plot title={t.maxThrustVsSpeed} height={240} xLabel={`V [${q.u("speed")}]`} yLabel={`T [${q.u("force")}]`} series={[{ x: res.speeds.map((p) => q.v("speed", p.v)), y: res.speeds.map((p) => q.v("force", p.thrust)), markers: true }]} />
              <Plot title={t.effVsSpeed} height={240} xLabel={`V [${q.u("speed")}]`} yLabel="η" yDomain={[0, 1]} series={[{ x: res.speeds.map((p) => q.v("speed", p.v)), y: res.speeds.map((p) => Math.max(0, p.eta)), label: t.propeller }, { x: res.speeds.map((p) => q.v("speed", p.v)), y: res.speeds.map((p) => Math.max(0, p.etaTotal)), color: "var(--test)", label: t.total }]} />
              <Plot title={t.thrustVsThrottle} height={240} xLabel={`${t.throttle} [%]`} yLabel={`${t.thrust} [${q.u("gram")}]`} series={[{ x: tb.map((p) => p.throttle * 100), y: tb.map((p) => q.v("gram", grams(p.thrust))), markers: true }]} />
              <Plot title={t.currentVsThrottle} height={240} xLabel={`${t.throttle} [%]`} yLabel="I [A]" series={[{ x: tb.map((p) => p.throttle * 100), y: tb.map((p) => p.iMotor), markers: true, label: t.motor }, { x: tb.map((p) => p.throttle * 100), y: tb.map((p) => p.iBatt), color: "var(--test)", label: t.battery }]} />
            </div>
            <ThrottleTable t={t} rows={tb} />
            <div class="btnrow">
              <button class="plain" onClick={csv}>
                {t.exportTable}
              </button>
            </div>
          </>
        )}
        {prop.error && !error && <SolveError t={t} error={prop.error} />}
        {prop.res && (
          <div class="grid2">
            <Plot title="CT – J" height={230} xLabel="J" yLabel="CT" series={curve("ct")} />
            <Plot title="CP – J" height={230} xLabel="J" yLabel="CP" series={curve("cp")} />
            <Plot title="η – J" height={230} xLabel="J" yLabel="η" series={curve("eta")} />
            <Plot title={t.bladeShape} height={230} xLabel="r/R" yLabel="β [°], 100·c/R" series={[{ x: prop.res.geometry.map((g) => g[0]), y: prop.res.geometry.map((g) => g[2]), label: "β" }, { x: prop.res.geometry.map((g) => g[0]), y: prop.res.geometry.map((g) => g[1] * 100), color: "var(--test)", label: "100·c/R" }]} />
          </div>
        )}
      </div>
    </div>
  );
}
