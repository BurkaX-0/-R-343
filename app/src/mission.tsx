// Görev: fazların listesi, enerji bütçesi, batarya durumu.
import { useSummary } from "./summary";
import { Bands, SolveError } from "./notice";
import { Strings } from "./i18n";
import { useDocVersion, useField } from "./project";
import { Plot } from "./plot";
import { Num, Quantity, useQ } from "./unitsys";
import { saveText } from "./files";
import { useSolve } from "./useSolve";
import { aeroArgs, AeroInputs } from "./performance";
import { copterArgs } from "./multirotor";
import { BatteryInfo, batteryArgs, clock, driveArgs, envArgs, EnvInputs, n, need, Warnings } from "./drive";

type Kind = "idle" | "hover" | "vclimb" | "vdescent" | "transition" | "back" | "cruise" | "climb" | "descent";
interface PhaseF {
  kind: Kind;
  time: string;
  speed: string;
  rate: string;
  height: string;
}
interface PhaseR {
  time: number;
  distance: number;
  energy: number;
  power: number;
  powerMax: number;
  socEnd: number;
  vMin: number | null;
  iMax: number;
  status: string;
}
interface MissionRes {
  phases: PhaseR[];
  ok: boolean;
  time: number;
  distance: number;
  energy: number;
  socEnd: number;
  reserveTimes: { hover: number | null; cruise: number | null } | null;
  vStall: number;
  vTransition: number;
  warnings: string[];
  battery: BatteryInfo;
}
const ph = (kind: Kind, o: Partial<PhaseF> = {}): PhaseF => ({ kind, time: "60", speed: "15", rate: "2", height: "50", ...o });
const VTOL_DEF = [ph("vclimb", { height: "30", rate: "2" }), ph("transition"), ph("climb", { height: "70", rate: "2" }), ph("cruise", { time: "600" }), ph("descent", { height: "70", rate: "1.5" }), ph("back"), ph("vdescent", { height: "30", rate: "1.5" })];
const FW_DEF = [ph("climb", { height: "100" }), ph("cruise", { time: "900" }), ph("descent", { height: "100", rate: "1.5" })];
const FIELDS: Record<Kind, ("time" | "speed" | "rate" | "height")[]> = {
  idle: ["time"],
  hover: ["time"],
  vclimb: ["height", "rate"],
  vdescent: ["height", "rate"],
  transition: [],
  back: [],
  cruise: ["speed", "time"],
  climb: ["speed", "rate", "height"],
  descent: ["speed", "rate", "height"],
};

export function MissionWorkspace({ t, active, vtol }: { t: Strings; active: boolean; vtol: boolean }) {
  const ver = useDocVersion();
  const q = useQ();
  const [phases, setPhases] = useField<PhaseF[]>(vtol ? "mission.vtol" : "mission.fixed", vtol ? VTOL_DEF : FW_DEF);
  const [liftCda, setLiftCda] = useField("mission.liftCda", "0.006");
  const { res, args, error, stale, busy } = useSolve<MissionRes>(
    t,
    "mission",
    async () => ({
      aircraft: await aeroArgs(),
      drive: driveArgs("fwd"),
      battery: batteryArgs(),
      env: envArgs(),
      lift: vtol ? copterArgs(true) : undefined,
      liftCda: vtol ? need(liftCda) : 0,
      phases: phases.map((p) => ({ kind: p.kind, ...Object.fromEntries(FIELDS[p.kind].map((k) => [k, need(p[k])])) })),
    }),
    [ver],
    active,
  );
  const kindAt = (i: number): Kind => (args?.phases as { kind: Kind }[] | undefined)?.[i]?.kind ?? "cruise";
  const kinds: Kind[] = vtol ? ["idle", "vclimb", "hover", "transition", "climb", "cruise", "descent", "back", "vdescent"] : ["idle", "climb", "cruise", "descent"];
  const patch = (i: number, o: Partial<PhaseF>) => setPhases(phases.map((p, k) => (k === i ? { ...p, ...o } : p)));
  const move = (i: number, d: number) => {
    const a = [...phases];
    [a[i], a[i + d]] = [a[i + d], a[i]];
    setPhases(a);
  };
  const Q: Record<string, [string, Quantity | undefined]> = { time: ["s", undefined], speed: ["", "speed"], rate: ["", "climb"], height: ["", "alt"] };
  const T: number[] = [0];
  const S: number[] = [100];
  const pw: { x: number[]; y: number[] } = { x: [], y: [] };
  for (const r of res?.phases ?? []) {
    const t0 = T[T.length - 1];
    pw.x.push(t0, t0 + r.time / 60);
    pw.y.push(r.power, r.power);
    T.push(t0 + r.time / 60);
    S.push(r.socEnd * 100);
  }
  const csv = () => {
    const l = ["phase,time_s,distance_m,energy_Wh,avg_W,max_W,soc_end,min_V,max_A,status"];
    res?.phases.forEach((r, i) => l.push([kindAt(i), r.time, r.distance, r.energy, r.power, r.powerMax, r.socEnd, r.vMin ?? "", r.iMax, r.status].join(",")));
    void saveText(l.join("\n"), "mission.csv", "text/csv");
  };
  useSummary("navMission", active, !busy && (res != null || error != null), error || !res ? t.sumError : res.ok ? `${clock(res.time)}, ${n(Math.max(0, res.socEnd) * 100, 0)} %` : t.sumFails, error != null || !res?.ok, ver);
  return (
    <div class="workspace">
      <aside class="inputs wide">
        <section>
          <h3>{t.missionPhases}</h3>
          <ol class="phases">
            {phases.map((p, i) => (
              <li key={i}>
                <div class="phase-head">
                  <select aria-label={`${t.phaseKind} ${i + 1}`} value={p.kind} onChange={(e) => patch(i, { kind: e.currentTarget.value as Kind })}>
                    {kinds.map((k) => (
                      <option key={k} value={k}>
                        {t[`ph_${k}`]}
                      </option>
                    ))}
                  </select>
                  <button class="plain" disabled={i === 0} aria-label={t.phaseUp(i + 1)} title={t.moveUp} onClick={() => move(i, -1)}>
                    ↑
                  </button>
                  <button class="plain" disabled={i === phases.length - 1} aria-label={t.phaseDown(i + 1)} title={t.moveDown} onClick={() => move(i, 1)}>
                    ↓
                  </button>
                  <button class="plain" disabled={phases.length === 1} aria-label={t.phaseRemove(i + 1)} title={t.remove} onClick={() => setPhases(phases.filter((_, k) => k !== i))}>
                    ×
                  </button>
                </div>
                {FIELDS[p.kind].length > 0 && (
                  <div class="row3">
                    {FIELDS[p.kind].map((k) => (
                      <Num key={k} label={t[`pf_${k}`]} unit={Q[k][1] ? undefined : Q[k][0]} q={Q[k][1]} value={p[k]} set={(v) => patch(i, { [k]: v })} />
                    ))}
                  </div>
                )}
              </li>
            ))}
          </ol>
          <button class="plain" onClick={() => setPhases([...phases, ph("cruise")])}>
            {t.addPhase}
          </button>
        </section>
        <AeroInputs t={t} />
        {vtol && (
          <section>
            <h3>{t.liftSystem}</h3>
            <Num label={t.liftCda} q="area" value={liftCda} set={setLiftCda} />
            <p class="note">{t.liftCdaNote}</p>
          </section>
        )}
        <EnvInputs t={t} />
      </aside>
      <div class={stale ? "plots stale" : "plots"}>
        {error && (
          <SolveError t={t} error={error} stale={stale} />
        )}
        {busy && <p class="note">{t.computingPolars}</p>}
        {res && (
          <>
            <dl class="readout big four">
              <dt>{t.totalTime}</dt>
              <dd>{clock(res.time)}</dd>
              <dt>{t.distance}</dt>
              <dd>{q.f("dist", res.distance / 1000, 1)}</dd>
              <dt>{t.energyUsed}</dt>
              <dd>{n(res.energy, 0)} Wh</dd>
              <dt>{t.batteryLeft}</dt>
              <dd>{n(Math.max(0, res.socEnd) * 100, 0)} %</dd>
            </dl>
            <Bands t={t} untested={t.bandMission} />
            {res.phases.map((r, i) => r.status !== "ok" && <p key={i} class="error">{`${i + 1}. ${t[`ph_${kindAt(i)}`]}: ${(t as unknown as Record<string, string>)[`ms_${r.status}`]}`}</p>)}
            <Warnings t={t} list={res.warnings} />
            {res.ok && <p class="note">{t.missionOk}</p>}
            {res.reserveTimes && (
              <p class="note">
                {res.reserveTimes.hover != null && `${t.reserveHover}: ${clock(res.reserveTimes.hover)}. `}
                {res.reserveTimes.cruise != null && `${t.reserveCruise}: ${clock(res.reserveTimes.cruise)}.`}
              </p>
            )}
            <p class="note">
              {t.stallSpeed}: {q.f("speed", res.vStall, 1)}
              {vtol && `. ${t.transitionEnd}: ${q.f("speed", res.vTransition, 1)}`}
            </p>
            <div class="table-wrap">
              <table class="results">
                <thead>
                  <tr>
                    <th>{t.phaseKind}</th>
                    <th>{t.pf_time}</th>
                    <th>
                      {t.distance} [{q.u("dist")}]
                    </th>
                    <th>{t.avgPower} [W]</th>
                    <th>{t.energy} [Wh]</th>
                    <th>{t.batteryLeft}</th>
                    <th>{t.minVoltage} [V]</th>
                    <th>{t.maxCurrent} [A]</th>
                  </tr>
                </thead>
                <tbody>
                  {res.phases.map((r, i) => (
                    <tr key={i}>
                      <td>
                        {i + 1}. {t[`ph_${kindAt(i)}`]}
                      </td>
                      <td>{clock(r.time)}</td>
                      <td>{n(q.v("dist", r.distance / 1000), 2)}</td>
                      <td>{n(r.power, 0)}</td>
                      <td>{n(r.energy, 1)}</td>
                      <td>{n(Math.max(0, r.socEnd) * 100, 0)} %</td>
                      <td>{n(r.vMin, 1)}</td>
                      <td>{n(r.iMax, 0)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            <div class="grid2">
              <Plot title={t.batteryVsTime} height={240} xLabel="t [min]" yLabel="[%]" yDomain={[0, 100]} series={[{ x: T, y: S, markers: true }]} />
              <Plot title={t.powerVsTime} height={240} xLabel="t [min]" yLabel="P [W]" series={[{ x: pw.x, y: pw.y }]} />
            </div>
            <p class="note">{t.missionNote}</p>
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
