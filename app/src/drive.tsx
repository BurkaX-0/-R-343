// İtki hattı, batarya ve ortam girişleri: İtki, Multirotor, Performans ve
// Görev sekmelerinin ortak alanları. Değerler projede tutulur.
import { useEffect, useState } from "preact/hooks";
import { Strings } from "./i18n";
import { fieldValue, useField } from "./project";
import { Num, parseNum, Quantity, useQ } from "./unitsys";
import { badInput } from "./useSolve";

export interface MotorF {
  name: string;
  kv: string;
  rm: string;
  i0: string;
  v0: string;
  iMax: string;
  mass: string;
  gear: string;
}
/** UIUC'de ölçülmüş pala aileleri; adlar markadır, çevrilmez */
export const FAMILIES = [
  ["electric", "APC Thin Electric (E)"],
  ["slowfly", "APC Slow Flyer (SF)"],
  ["apcsp", "APC Sport"],
  ["apccf", "APC Carbon"],
  ["apc29ff", "APC Free Flight"],
  ["ance", "Aeronaut Carbon Electric"],
  ["grcp", "Graupner CAM"],
  ["grcsp", "Graupner CAM Slim"],
  ["grsn", "Graupner Super Nylon"],
  ["gwsdd", "GWS Direct Drive"],
  ["gwssf", "GWS Slow Flyer"],
  ["kavfk", "Kavon"],
  ["kyosho", "Kyosho"],
  ["ma", "Master Airscrew"],
  ["mae", "Master Airscrew Electric"],
  ["magf", "Master Airscrew G/F"],
  ["mas", "Master Airscrew Scimitar"],
  ["zin", "Zingali"],
] as const;
export interface PropF {
  diameter: string;
  pitch: string;
  blades: string;
  family: string;
  width: string;
  calib: boolean;
  cRpm: string;
  /** [g] */
  cThrust: string;
  cPower: string;
  table: string;
  geometry: string;
}
export interface BatteryF {
  chemistry: "lipo" | "lihv" | "liion";
  series: string;
  parallel: string;
  cellAh: string;
  cRate: string;
  rCell: string;
  temp: string;
}
export interface EnvF {
  altitude: string;
  deltaT: string;
  avionics: string;
  reserve: string;
}
export type Side = "fwd" | "lift";

export const MOTOR: Record<Side, MotorF> = {
  fwd: { name: "", kv: "900", rm: "80", i0: "0.7", v0: "10", iMax: "35", mass: "90", gear: "1" },
  lift: { name: "", kv: "900", rm: "95", i0: "0.6", v0: "10", iMax: "25", mass: "60", gear: "1" },
};
export const PROP: Record<Side, PropF> = {
  fwd: { diameter: "11", pitch: "5.5", blades: "2", family: "electric", width: "1", calib: false, cRpm: "", cThrust: "", cPower: "", table: "", geometry: "" },
  lift: { diameter: "10", pitch: "4.5", blades: "2", family: "slowfly", width: "1", calib: false, cRpm: "", cThrust: "", cPower: "", table: "", geometry: "" },
};
const ESC = { a: "40", r: "" };
const COUNT: Record<Side, string> = { fwd: "1", lift: "4" };
const BATTERY: BatteryF = { chemistry: "lipo", series: "3", parallel: "1", cellAh: "5", cRate: "45", rCell: "", temp: "25" };
const ENV: EnvF = { altitude: "0", deltaT: "0", avionics: "5", reserve: "20" };

const opt = (s: string) => (s.trim() === "" ? undefined : need(s));
/** Zorunlu sayı; boş ya da geçersizse hesap çağrılmaz */
export const need = (s: string) => {
  const v = parseNum(s);
  if (!Number.isFinite(v)) throw badInput();
  return v;
};

const whole = (s: string) => {
  const v = need(s);
  if (!Number.isInteger(v)) throw badInput("wholeNumbers");
  // Çekirdek negatif ya da çok büyük tam sayıyı okuyamaz; sınır iletisini yine o verir
  return Math.min(Math.max(v, 0), 1e6);
};

/** Alanlardan API girdisi; geçersiz sayı varsa hata fırlatır */
export function driveArgs(side: Side) {
  const m = fieldValue(`${side}.motor`, MOTOR[side]);
  const p = fieldValue(`${side}.prop`, PROP[side]);
  const e = fieldValue(`${side}.esc`, ESC);
  // Kutu işaretli ama devir ve itki boşsa ayar henüz yok; biri yazılmışsa ikisi de gerekir
  const calib = p.calib && (p.cRpm.trim() !== "" || p.cThrust.trim() !== "");
  return {
    motor: { kv: need(m.kv), rm: need(m.rm), i0: need(m.i0), v0: need(m.v0), iMax: opt(m.iMax) ?? 0, mass: need(m.mass), gear: need(m.gear) },
    prop: {
      diameter: need(p.diameter),
      pitch: need(p.pitch),
      blades: whole(p.blades),
      family: p.family,
      width: need(p.width),
      table: p.table,
      geometry: p.geometry,
      calib: calib ? { rpm: need(p.cRpm), thrust: need(p.cThrust) * 0.00980665, power: opt(p.cPower) ?? 0 } : undefined,
    },
    escA: need(e.a),
    escR: opt(e.r),
    count: whole(fieldValue(`${side}.count`, COUNT[side])),
  };
}
export function batteryArgs() {
  const b = fieldValue("bat", BATTERY);
  return { chemistry: b.chemistry, series: whole(b.series), parallel: whole(b.parallel), cellAh: need(b.cellAh), cRate: need(b.cRate), rCell: opt(b.rCell), temp: need(b.temp) };
}
export function envArgs() {
  const e = fieldValue("env", ENV);
  return { altitude: need(e.altitude), deltaT: need(e.deltaT), avionics: need(e.avionics), reserve: need(e.reserve) / 100 };
}

// Kullanıcının kendi motorları (bu bilgisayarda). Hazır iki kayıt üreticinin
// yayımladığı MN3508 değerleridir (store.tmotor.com, id=354).
const LIB = "gr343.motors";
const BUILTIN: MotorF[] = [
  { name: "T-Motor MN3508 KV380", kv: "380", rm: "205", i0: "0.4", v0: "10", iMax: "", mass: "82", gear: "1" },
  { name: "T-Motor MN3508 KV700", kv: "700", rm: "72", i0: "0.5", v0: "10", iMax: "", mass: "82", gear: "1" },
];
const libSubs = new Set<() => void>();
function library(): MotorF[] {
  try {
    const v = JSON.parse(localStorage.getItem(LIB) ?? "[]");
    return Array.isArray(v) ? v.filter((m) => m && typeof m.name === "string" && typeof m.kv === "string") : [];
  } catch {
    return [];
  }
}

export function DriveInputs({ t, side, countLabel }: { t: Strings; side: Side; countLabel: string }) {
  const [m, setM] = useField<MotorF>(`${side}.motor`, MOTOR[side]);
  const [p, setP] = useField<PropF>(`${side}.prop`, PROP[side]);
  const [esc, setEsc] = useField(`${side}.esc`, ESC);
  const [count, setCount] = useField(`${side}.count`, COUNT[side]);
  // VTOL'de iki sayfa aynı listeyi kullanır: biri kaydedince öteki de yenilenir
  const [lib, setLib] = useState(library);
  useEffect(() => {
    const f = () => setLib(library());
    libSubs.add(f);
    return () => void libSubs.delete(f);
  }, []);
  const M = (k: keyof MotorF, label: string, unit = "", optional = false, q?: Quantity) => <Num label={label} unit={q ? undefined : unit} q={q} value={m[k]} optional={optional} placeholder={optional ? t.unknown : undefined} set={(v) => setM({ ...m, [k]: v })} />;
  const P = (k: "diameter" | "pitch" | "blades" | "width" | "cRpm" | "cThrust" | "cPower", label: string, unit = "", optional = false, q?: Quantity) => <Num label={label} unit={q ? undefined : unit} q={q} value={p[k]} optional={optional} ok={k === "blades" ? Number.isInteger : undefined} set={(v) => setP({ ...p, [k]: v })} />;
  const store = (add: MotorF[]) => {
    const list = [...add, ...library().filter((q) => q.name !== m.name)];
    setLib(list);
    try {
      localStorage.setItem(LIB, JSON.stringify(list));
      libSubs.forEach((f) => f());
    } catch {
      /* depolama kapalı */
    }
  };
  const all = [...lib, ...BUILTIN];
  return (
    <>
      <section>
        <h3>{t.propeller}</h3>
        <div class="grid2f">
          {P("diameter", t.diameter, "in")}
          {P("pitch", t.pitch, "in")}
          {P("blades", t.bladeCount)}
          <label class="field">
            <span>{t.bladeFamily}</span>
            <select value={p.family} onChange={(e) => setP({ ...p, family: e.currentTarget.value })}>
              {FAMILIES.map(([k, n]) => (
                <option key={k} value={k}>
                  {n}
                </option>
              ))}
            </select>
          </label>
          <Num label={countLabel} ok={Number.isInteger} value={count} set={setCount} />
          {P("width", t.bladeWidth)}
        </div>
        <details class="edit">
          <summary>{t.propMeasured}</summary>
          <label class="check">
            <input type="checkbox" checked={p.calib} onChange={(e) => setP({ ...p, calib: e.currentTarget.checked })} />
            {t.propCalib}
          </label>
          {p.calib && (
            <div class="row3">
              {P("cRpm", t.rpm)}
              {P("cThrust", t.thrust, "", false, "gram")}
              {P("cPower", t.shaftPower, "W", true)}
            </div>
          )}
          <label class="field">
            <span>{t.propTable}</span>
            <textarea rows={4} value={p.table} placeholder={"J  CT  CP\n0.0  0.098  0.037"} onInput={(e) => setP({ ...p, table: e.currentTarget.value })} />
          </label>
          <label class="field">
            <span>{t.propGeometry}</span>
            <textarea rows={4} value={p.geometry} placeholder={"r/R  c/R  β°\n0.15  0.13  32.8"} onInput={(e) => setP({ ...p, geometry: e.currentTarget.value })} />
          </label>
          <p class="note">{t.propMeasuredNote}</p>
        </details>
      </section>
      <section>
        <h3>{t.motor}</h3>
        <label class="field">
          <span>{t.motorLibrary}</span>
          <select
            value=""
            onChange={(e) => {
              const f = all[Number(e.currentTarget.value)];
              if (f) setM(f);
              e.currentTarget.value = "";
            }}
          >
            <option value="">{t.chooseMotor}</option>
            {all.map((q, i) => (
              <option key={i} value={i}>
                {q.name}
              </option>
            ))}
          </select>
        </label>
        <div class="grid2f">
          <label class="field">
            <span>{t.name}</span>
            <input value={m.name} onInput={(e) => setM({ ...m, name: e.currentTarget.value })} />
          </label>
          {M("kv", "Kv", "rpm/V")}
          {M("rm", t.motorR, "mΩ")}
          {M("i0", t.noLoadI, "A")}
          {M("v0", t.noLoadV, "V")}
          {M("iMax", t.iLimit, "A", true)}
          {M("mass", t.mass, "", false, "gram")}
          {M("gear", t.gearRatio)}
          <Num label={t.escLimit} unit="A" value={esc.a} set={(v) => setEsc({ ...esc, a: v })} />
          <Num label={t.escR} unit="mΩ" value={esc.r} optional placeholder={t.auto} set={(v) => setEsc({ ...esc, r: v })} />
        </div>
        <div class="btnrow">
          <button class="plain" disabled={!m.name.trim()} onClick={() => store([m])}>
            {t.saveMotor}
          </button>
          {lib.some((q) => q.name === m.name) && (
            <button class="plain" onClick={() => store([])}>
              {t.deleteMotor}
            </button>
          )}
        </div>
      </section>
    </>
  );
}

export function BatteryInputs({ t }: { t: Strings }) {
  const [b, setB] = useField<BatteryF>("bat", BATTERY);
  const B = (k: "series" | "parallel" | "cellAh" | "cRate" | "rCell", label: string, unit = "", optional = false) => <Num label={label} unit={unit} value={b[k]} optional={optional} placeholder={optional ? t.auto : undefined} ok={k === "series" || k === "parallel" ? Number.isInteger : undefined} set={(v) => setB({ ...b, [k]: v })} />;
  return (
    <section>
      <h3>{t.battery}</h3>
      <div class="grid2f">
        <label class="field">
          <span>{t.chemistry}</span>
          <select value={b.chemistry} onChange={(e) => setB({ ...b, chemistry: e.currentTarget.value as BatteryF["chemistry"] })}>
            <option value="lipo">LiPo</option>
            <option value="lihv">LiHV</option>
            <option value="liion">Li-ion</option>
          </select>
        </label>
        {B("cellAh", t.cellCapacity, "Ah")}
        {B("series", t.series, "S")}
        {B("parallel", t.parallel, "P")}
        {B("cRate", t.cRating, "C")}
        {B("rCell", t.cellR, "mΩ", true)}
        <Num label={t.batteryTemp} q="temp" value={b.temp} set={(v) => setB({ ...b, temp: v })} />
      </div>
    </section>
  );
}

export function EnvInputs({ t }: { t: Strings }) {
  const [e, setE] = useField<EnvF>("env", ENV);
  return (
    <section>
      <h3>{t.conditions}</h3>
      <div class="grid2f">
        <Num label={t.altitude} q="alt" value={e.altitude} set={(v) => setE({ ...e, altitude: v })} />
        <Num label={t.isaOffset} q="dtemp" value={e.deltaT} set={(v) => setE({ ...e, deltaT: v })} />
        <Num label={t.avionics} unit="W" value={e.avionics} set={(v) => setE({ ...e, avionics: v })} />
        <Num label={t.reserve} unit="%" value={e.reserve} set={(v) => setE({ ...e, reserve: v })} />
      </div>
    </section>
  );
}

export interface OpPoint {
  rpm: number;
  throttle: number;
  thrust: number;
  thrustTotal: number;
  prop: { eta: number; stalled: number; tipMach: number; ct: number; cp: number };
  iMotor: number;
  vMotor: number;
  pElec: number;
  pShaft: number;
  etaMotor: number;
  escLoss: number;
  pBattTotal: number;
  iBatt: number;
  vBatt: number;
  motorTemp: number;
  gPerW: number | null;
}
export interface BatteryInfo {
  energy: number;
  usable: number;
  capacity: number;
  resistance: number;
  rCell: number;
  vFull: number;
  iMax: number;
  ocv: [number, number][];
}

export const n = (v: number | null | undefined, d = 1) => (v == null || !Number.isFinite(v) ? "—" : v.toFixed(d).replace("-", "−"));
export const clock = (s: number | null | undefined) => {
  if (s == null || !Number.isFinite(s)) return "—";
  const m = Math.floor(s / 60);
  return m >= 100 ? `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, "0")} min` : `${m}:${String(Math.floor(s % 60)).padStart(2, "0")} min`;
};
export const grams = (N: number) => N / 0.00980665;

export function Warnings({ t, list }: { t: Strings; list: string[] }) {
  const q = useQ();
  // Metindeki sıcaklıklar seçili birime çevrilir
  const temps = (m: string) => m.replace(/(\d+) °C/g, (_, c) => `${Math.round(q.v("temp", Number(c)))} ${q.u("temp")}`);
  return (
    <>
      {list.map((w) => (
        <p key={w} class={/near|marginal|cutoff|hot/.test(w) ? "caution" : "error"}>
          {temps((t as unknown as Record<string, string>)[`w_${w}`] ?? w)}
        </p>
      ))}
    </>
  );
}

/** Gaz çizelgesinin CSV satırları: ekrandaki sütunlar (SI) ve ayrıntıları */
export const throttleCsv = (rows: OpPoint[]) => [
  "throttle,rpm,thrust_g,motor_A,input_W,g/W,motor_eta,motor_C,thrust_N,motor_V,motor_W,shaft_W,battery_W,battery_V,prop_eta",
  ...rows.map((r) => [r.throttle, r.rpm, grams(r.thrust), r.iMotor, r.pElec + r.escLoss, r.gPerW, r.etaMotor, r.motorTemp, r.thrust, r.vMotor, r.pElec, r.pShaft, r.pBattTotal, r.vBatt, r.prop.eta].join(",")),
];

/** Gaz–itki–akım çizelgesi */
export function ThrottleTable({ t, rows }: { t: Strings; rows: OpPoint[] }) {
  const q = useQ();
  return (
    <div class="table-wrap">
      <table class="results">
        <thead>
          <tr>
            <th>{t.throttle}</th>
            <th>{t.rpm}</th>
            <th>
              {t.thrustEach} [{q.u("gram")}]
            </th>
            <th>{t.motorCurrent} [A]</th>
            <th>{t.inputPower} [W]</th>
            <th>g/W</th>
            <th>{t.motorEff}</th>
            <th>
              {t.motorTemp} [{q.u("temp")}]
            </th>
          </tr>
        </thead>
        <tbody>
          {rows
            .filter((_, k) => k % 2 === 0 || k === rows.length - 1)
            .map((r, k) => (
              <tr key={k}>
                <td>{n(r.throttle * 100, 0)} %</td>
                <td>{n(r.rpm, 0)}</td>
                <td>{n(q.v("gram", grams(r.thrust)), q.u("gram") === "g" ? 0 : 1)}</td>
                <td>{n(r.iMotor)}</td>
                <td>{n(r.pElec + r.escLoss, 0)}</td>
                <td>{n(r.gPerW)}</td>
                <td>{n(r.etaMotor * 100, 0)} %</td>
                <td>{n(q.v("temp", r.motorTemp), 0)}</td>
              </tr>
            ))}
        </tbody>
      </table>
    </div>
  );
}
