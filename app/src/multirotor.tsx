// Multirotor (ve VTOL kaldırma sistemi): askı, ileri uçuş, süre, uyarılar, parça önerisi.
import { useSummary } from "./summary";
import { Bands, SolveError } from "./notice";
import { useState } from "preact/hooks";
import { call } from "./api";
import { Strings } from "./i18n";
import { fieldValue, useDocVersion, useField } from "./project";
import { Plot } from "./plot";
import { Num, parseNum, useQ } from "./unitsys";
import { saveText } from "./files";
import { useSolve } from "./useSolve";
import { apiError } from "./errors";
import { BatteryInfo, BatteryInputs, batteryArgs, clock, driveArgs, DriveInputs, EnvInputs, envArgs, grams, MOTOR, MotorF, n, need, OpPoint, PROP, PropF, throttleCsv, ThrottleTable, Warnings } from "./drive";

interface Flight {
  v: number;
  tilt: number;
  power: number;
  time: number | null;
  range: number | null;
  op: OpPoint;
}
interface CopterRes {
  hover: Flight | null;
  full: OpPoint;
  tw: number;
  warnings: string[];
  payload: number;
  diskLoading: number;
  forward: Flight[];
  bestTime: Flight | null;
  bestRange: Flight | null;
  maxSpeed: number | null;
  table: OpPoint[];
  battery: BatteryInfo;
}
interface Hit {
  diameter: number;
  pitch: number;
  kv: number;
  tw: number;
  time: number;
  throttle: number;
  current: number;
}

const SEARCH = { min: "8", max: "13", tw: "2" };
const LAYOUT = { coaxial: false, spacing: "0.3", cda: "0.02" };
export function copterArgs(vtol: boolean) {
  const l = fieldValue("lift.layout", LAYOUT);
  return { drive: driveArgs("lift"), battery: batteryArgs(), env: envArgs(), mass: need(fieldValue(vtol ? "plane.massText" : "copter.mass", vtol ? "1.5" : "1.6")), coaxial: l.coaxial, spacing: need(l.spacing), cda: need(l.cda) };
}

/** Arama sonuçlarının geçerli olduğu girdiler. "Kullan" düğmesinin değiştirdiği
 *  alanlar dışarıda: kullanıcı önerileri art arda deneyebilsin. */
function searchKey(vtol: boolean): string {
  try {
    const { drive, ...rest } = copterArgs(vtol);
    const { blades, family, width } = drive.prop;
    const { kv, rm, i0, ...motor } = drive.motor;
    return JSON.stringify([rest, blades, family, width, motor, drive.escA, drive.escR, drive.count, fieldValue("lift.search", SEARCH)]);
  } catch {
    return "";
  }
}

export function MultirotorWorkspace({ t, vtol, active }: { t: Strings; vtol: boolean; active: boolean }) {
  const ver = useDocVersion();
  const q = useQ();
  const [mass, setMass] = useField(vtol ? "plane.massText" : "copter.mass", vtol ? "1.5" : "1.6");
  const [lay, setLay] = useField("lift.layout", LAYOUT);
  const [motor, setMotor] = useField<MotorF>("lift.motor", MOTOR.lift);
  const [prop, setProp] = useField<PropF>("lift.prop", PROP.lift);
  const [range, setRange] = useField("lift.search", SEARCH);
  const [found, setFound] = useState<{ items: Hit[]; key: string; motor: MotorF } | null>(null);
  const [searching, setSearching] = useState(false);
  const [sErr, setSErr] = useState<string | null>(null);
  const hits = found && found.key === searchKey(vtol) ? found.items : null;
  const { res, args, error, stale, busy } = useSolve<CopterRes>(t, "copter", () => copterArgs(vtol), [ver], active);
  const search = async () => {
    setSearching(true);
    setSErr(null);
    try {
      setFound(null);
      const key = searchKey(vtol);
      const { items } = await call<{ items: Hit[] }>("suggest", { copter: copterArgs(vtol), dMin: need(range.min), dMax: need(range.max), twMin: need(range.tw) });
      setFound({ items, key, motor });
    } catch (e) {
      setSErr(e instanceof Error ? e.message : String(e));
    } finally {
      setSearching(false);
    }
  };
  // Sonucun ait olduğu pervane: alanlar o sırada değişmiş olabilir
  const solved = (args as unknown as ReturnType<typeof copterArgs> | null)?.drive.prop;
  const f = res?.forward ?? [];
  const V = f.map((p) => q.v("speed", p.v));
  const tb = res?.table ?? [];
  const csv = () => {
    const l = throttleCsv(tb);
    if (!vtol && f.length > 1) l.push("", "speed_m/s,tilt_deg,battery_W,time_s,range_m,throttle,rpm,motor_A");
    for (const p of vtol || f.length < 2 ? [] : f) l.push([p.v, p.tilt, p.power, p.time ?? "", p.range ?? "", p.op.throttle, p.op.rpm, p.op.iMotor].join(","));
    void saveText(l.join("\n"), "multirotor.csv", "text/csv");
  };
  const limit = res?.warnings.some((w) => !/near|marginal|cutoff|hot/.test(w));
  useSummary(vtol ? "navLift" : "navMultirotor", active, !busy && (res != null || error != null), error || !res ? t.sumError : limit ? t.sumLimit : `${clock(res.hover?.time)}, T/W ${n(res.tw, 1)}`, error != null || !!limit, ver);
  return (
    <div class="workspace">
      <aside class="inputs wide">
        <section>
          <h3>{vtol ? t.liftSystem : t.airframe}</h3>
          <div class="grid2f">
            <Num label={t.takeoffMass} q="mass" value={mass} set={setMass} />
            <Num label={t.dragArea} q="area" value={lay.cda} set={(v) => setLay({ ...lay, cda: v })} />
          </div>
          <label class="check">
            <input type="checkbox" checked={lay.coaxial} onChange={(e) => setLay({ ...lay, coaxial: e.currentTarget.checked })} />
            {t.coaxial}
          </label>
          {lay.coaxial && <Num label={t.spacing} value={lay.spacing} set={(v) => setLay({ ...lay, spacing: v })} />}
          <p class="note">{vtol ? t.liftNote : t.massIncludes}</p>
        </section>
        <DriveInputs t={t} side="lift" countLabel={t.rotorCount} />
        <BatteryInputs t={t} />
        <EnvInputs t={t} />
        <section>
          <h3>{t.partFinder}</h3>
          <div class="row3">
            <Num label={t.dMin} unit="in" value={range.min} set={(v) => setRange({ ...range, min: v })} />
            <Num label={t.dMax} unit="in" value={range.max} set={(v) => setRange({ ...range, max: v })} />
            <Num label={t.twMin} value={range.tw} set={(v) => setRange({ ...range, tw: v })} />
          </div>
          <button class="primary" disabled={searching} onClick={search}>
            {searching ? t.computing : t.findParts}
          </button>
          <p class="note">{t.partFinderNote}</p>
          {sErr && <p class="error">{apiError(t, sErr)}</p>}
          {hits && hits.length === 0 && <p class="error">{t.noParts}</p>}
          {hits && hits.length > 0 && (
            <table class="results">
              <thead>
                <tr>
                  <th>{t.propeller}</th>
                  <th>Kv</th>
                  <th>T/W</th>
                  <th>{t.hoverTime}</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {hits.slice(0, 8).map((h, k) => (
                  <tr key={k}>
                    <td>
                      {+h.diameter.toFixed(1)}×{+h.pitch.toFixed(1)}
                    </td>
                    <td>{n(h.kv, 0)}</td>
                    <td>{n(h.tw, 2)}</td>
                    <td>{clock(h.time)}</td>
                    <td>
                      <button
                        class="link"
                        onClick={() => {
                          const m0 = found!.motor;
                          const k2 = h.kv / parseNum(m0.kv);
                          setProp({ ...prop, diameter: String(+h.diameter.toFixed(2)), pitch: String(h.pitch), calib: false, table: "", geometry: "" });
                          // Aynı motorun farklı sarımı: Rm ∝ 1/Kv², I0 ∝ Kv
                          setMotor({ ...motor, name: "", kv: n(h.kv, 0), rm: String(+(parseNum(m0.rm) / (k2 * k2)).toPrecision(4)), i0: String(+(parseNum(m0.i0) * k2).toPrecision(3)) });
                        }}
                      >
                        {t.use}
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </section>
      </aside>
      <div class={stale ? "plots stale" : "plots"}>
        {error && (
          <SolveError t={t} error={error} stale={stale} />
        )}
        {busy && <p class="note">{t.computing}</p>}
        {res && (
          <>
            <dl class="readout big four">
              <dt>{t.hoverTime}</dt>
              <dd>{clock(res.hover?.time)}</dd>
              <dt>T/W</dt>
              <dd>{n(res.tw, 2)}</dd>
              <dt>{t.hoverThrottle}</dt>
              <dd>{res.hover ? `${n(res.hover.op.throttle * 100, 0)} %` : "—"}</dd>
              <dt>{t.hoverPower}</dt>
              <dd>{res.hover ? `${n(res.hover.power, 0)} W` : "—"}</dd>
            </dl>
            {solved?.table.trim() ? <Bands t={t} items={[t.bandTable]} /> : solved?.calib ? <Bands t={t} items={[t.bandCalibrated, t.bandTemp]} /> : <Bands t={t} items={[t.bandHoverPower, t.bandHoverTime, t.bandTemp]} />}
            <Warnings t={t} list={res.warnings} />
            <div class="grid2">
              <dl class="readout">
                <dt>{t.maxThrust}</dt>
                <dd>{q.f("gram", grams(res.full.thrustTotal), 0)}</dd>
                <dt>{t.payloadTw2}</dt>
                <dd>{q.f("mass", res.payload, 2)}</dd>
                <dt>{t.fullCurrent}</dt>
                <dd>
                  {n(res.full.iMotor)} A / {n(res.full.iBatt)} A
                </dd>
                <dt>{t.batteryVoltage}</dt>
                <dd>{n(res.full.vBatt, 1)} V</dd>
                <dt>{t.diskLoading}</dt>
                <dd>{q.f("diskload", res.diskLoading, q.u("diskload") === "kg/m²" ? 1 : 2)}</dd>
              </dl>
              <dl class="readout">
                {!vtol && (
                  <>
                    <dt>{t.bestTimeSpeed}</dt>
                    <dd>
                      {q.f("speed", res.bestTime?.v, 0)}, {clock(res.bestTime?.time)}
                    </dd>
                    <dt>{t.bestRangeSpeed}</dt>
                    <dd>
                      {q.f("speed", res.bestRange?.v, 0)}, {q.f("dist", (res.bestRange?.range ?? NaN) / 1000, 1)}
                    </dd>
                    <dt>{t.maxSpeed}</dt>
                    <dd>{q.f("speed", res.maxSpeed, 0)}</dd>
                  </>
                )}
                <dt>{t.motorTemp}</dt>
                <dd>
                  {q.f("temp", res.hover?.op.motorTemp, 0)} / {q.f("temp", res.full.motorTemp, 0)}
                </dd>
                <dt>{t.batteryEnergy}</dt>
                <dd>{n(res.battery.energy, 0)} Wh</dd>
              </dl>
            </div>
            <p class="note no-screen">{t.copterAccuracy}</p>
            <div class="grid2">
              {f.length > 1 && !vtol && (
                <>
                  <Plot title={t.powerVsSpeed} height={240} xLabel={`V [${q.u("speed")}]`} yLabel="P [W]" series={[{ x: V, y: f.map((p) => p.power) }]} />
                  <Plot title={t.timeVsSpeed} height={240} xLabel={`V [${q.u("speed")}]`} yLabel="t [min]" series={[{ x: V, y: f.map((p) => (p.time ?? NaN) / 60) }]} />
                  <Plot title={t.rangeVsSpeed} height={240} xLabel={`V [${q.u("speed")}]`} yLabel={`R [${q.u("dist")}]`} series={[{ x: V, y: f.map((p) => q.v("dist", (p.range ?? NaN) / 1000)) }]} />
                  <Plot title={t.tiltVsSpeed} height={240} xLabel={`V [${q.u("speed")}]`} yLabel="θ [°]" series={[{ x: V, y: f.map((p) => p.tilt) }]} />
                </>
              )}
              <Plot title={t.thrustVsThrottle} height={240} xLabel={`${t.throttle} [%]`} yLabel={`${t.thrustEach} [${q.u("gram")}]`} series={[{ x: tb.map((p) => p.throttle * 100), y: tb.map((p) => q.v("gram", grams(p.thrust))), markers: true }]} />
              <Plot title={t.gwVsThrust} height={240} xLabel={`${t.thrustEach} [${q.u("gram")}]`} yLabel="g/W" series={[{ x: tb.map((p) => q.v("gram", grams(p.thrust))), y: tb.map((p) => p.gPerW ?? NaN), markers: true }]} />
            </div>
            <ThrottleTable t={t} rows={tb} />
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
