import { Component, ComponentChildren, Fragment, render } from "preact";
import { useEffect, useRef, useState } from "preact/hooks";
import { settled } from "./api";
import "./styles.css";
import { FixedWing, Multirotor, Vtol } from "./drawings";
import { Lang, STRINGS, Strings, loadLang, saveLang } from "./i18n";
import { AirfoilWorkspace } from "./airfoil";
import { DEFAULT_ROWS, Row, WingWorkspace } from "./wing";
import { PlaneWorkspace } from "./plane";
import { PropulsionWorkspace } from "./propulsion";
import { MultirotorWorkspace } from "./multirotor";
import { PerformanceWorkspace } from "./performance";
import { MissionWorkspace } from "./mission";
import { closeProject, forget, newProject, openProjectText, openRecent, Recent, recents, redo, renameProject, saveProject, undo, useDocVersion, useField, useProject, Vehicle } from "./project";
import { EXAMPLES } from "./examples";
import { Help, HelpKey } from "./help";
import { Notice } from "./notice";
import { clearSummaries, isOld, useSummaries } from "./summary";
import { Units, useUnits } from "./unitsys";
import { Theme, useTheme } from "./theme";
import { usePageKeys } from "./keys";

// Çevrilebilir düz metin anahtarları (sayı alan işlevler hariç)
type Key = { [K in keyof Strings]: Strings[K] extends string ? K : never }[keyof Strings];

const RELEASES = "https://github.com/BurkaX-0/GR-343/releases";
const printPage = async () => {
  if (window.__TAURI_INTERNALS__) {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("print_page");
  } else window.print();
};
const openReleases = async () => {
  if (window.__TAURI_INTERNALS__) {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("open_releases");
  } else window.open(RELEASES, "_blank", "noopener");
};
const VEHICLES: { id: Vehicle; name: Key; desc: Key; Drawing: () => preact.JSX.Element }[] = [
  { id: "fixed", name: "fixedName", desc: "fixedDesc", Drawing: FixedWing },
  { id: "multirotor", name: "multiName", desc: "multiDesc", Drawing: Multirotor },
  { id: "vtol", name: "vtolName", desc: "vtolDesc", Drawing: Vtol },
];

// Logo: Γ (sirkülasyon) çizilir, çünkü arayüz fontunda Yunan harfi yok.
function Logo() {
  return (
    <svg viewBox="0 0 246 64" role="img" aria-label="ΓR-343">
      <path d="M4 6h34v9H14v43H4z" fill="var(--ink)" />
      <text x="44" y="58" fill="var(--ink)" font-size="70" font-weight="700" font-family="var(--font)" letter-spacing="-1">
        R-343
      </text>
    </svg>
  );
}

function Start({ t, lang }: { t: Strings; lang: Lang }) {
  const [list, setList] = useState<Recent[]>(recents);
  const freshName = (base: string) => {
    let i = 1;
    while (list.some((r) => r.name === `${base} ${i}`)) i++;
    return `${base} ${i}`;
  };
  const [error, setError] = useState(false);
  const open = async (e: Event) => {
    const input = e.currentTarget as HTMLInputElement;
    const f = input.files?.[0];
    if (f) setError(!openProjectText(await f.text()));
    input.value = "";
  };
  const when = (at: number) => {
    const d = new Date(at);
    const loc = lang === "tr" ? "tr-TR" : "en-GB";
    const day = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
    const ago = Math.round((day(new Date()) - day(d)) / 864e5);
    const hour = d.toLocaleTimeString(loc, { hour: "2-digit", minute: "2-digit" });
    if (ago === 0) return `${t.today} ${hour}`;
    if (ago === 1) return `${t.yesterday} ${hour}`;
    return d.toLocaleDateString(loc, { day: "numeric", month: "long", year: "numeric" });
  };
  const vehicleName = (v: Vehicle) => t[VEHICLES.find((x) => x.id === v)!.name];
  return (
    <div class="start">
      <div class="brand">
        <Logo />
        <p>{t.tagline}</p>
      </div>
      <div class="start-cols">
        <section>
          <h2>{t.newProject}</h2>
          <div class="vehicles">
            {VEHICLES.map(({ id, name, desc, Drawing }) => (
              <button class="vehicle" key={id} onClick={() => newProject(id, freshName(t[name]), { "airfoil.reText": "200000" })}>
                <Drawing />
                <span>
                  <strong>{t[name]}</strong>
                  {t[desc]}
                </span>
              </button>
            ))}
          </div>
        </section>
        <div>
          <section class="recent">
            <h2>{t.recent}</h2>
            {list.length === 0 && <p>{t.recentEmpty}</p>}
            {list.length > 0 && (
              <ul>
                {list.map((r) => (
                  <li key={r.id}>
                    <button class="open" onClick={() => openRecent(r)}>
                      <strong>{r.name}</strong>
                      <span>
                        {vehicleName(r.vehicle)}, {when(r.at)}
                      </span>
                    </button>
                    <button
                      class="link"
                      aria-label={`${t.removeFromList}: ${r.name}`}
                      onClick={() => {
                        forget(r.id);
                        setList(recents());
                      }}
                    >
                      {t.removeFromList}
                    </button>
                  </li>
                ))}
              </ul>
            )}
            <label class="plain filebtn">
              {t.openProject}
              <input type="file" accept=".gr343,.json" onChange={open} />
            </label>
            {error && (
              <Notice title={t.errFile}>
                <p>{t.projectInvalid}</p>
              </Notice>
            )}
          </section>
          <section class="recent">
            <h2>{t.examples}</h2>
            <ul>
              {EXAMPLES.map((e) => (
                <li key={e.name}>
                  <button class="open" onClick={() => newProject(e.vehicle, t[e.name], e.doc)}>
                    <strong>{t[e.name]}</strong>
                  </button>
                </li>
              ))}
            </ul>
          </section>
        </div>
      </div>
    </div>
  );
}

const TABS: Record<Vehicle, HelpKey[]> = {
  fixed: ["airfoil", "navWing", "navPlane", "navPropulsion", "navPerformance", "navMission"],
  multirotor: ["navMultirotor", "airfoil"],
  vtol: ["airfoil", "navWing", "navPlane", "navLift", "navPropulsion", "navPerformance", "navMission"],
};

const GROUP: Record<HelpKey, "groupGeometry" | "groupPower" | "groupFlight"> = {
  airfoil: "groupGeometry",
  navWing: "groupGeometry",
  navPlane: "groupGeometry",
  navLift: "groupPower",
  navMultirotor: "groupPower",
  navPropulsion: "groupPower",
  navPerformance: "groupFlight",
  navMission: "groupFlight",
};

function ModuleShell({ t, lang }: { t: Strings; lang: Lang }) {
  const { meta, canUndo, canRedo } = useProject();
  const vehicle = meta!.vehicle;
  const sums = useSummaries();
  useDocVersion();
  useEffect(() => clearSummaries, []);
  useEffect(() => document.querySelector<HTMLElement>('.tabs [aria-current="page"]')?.focus(), []);
  const tabs = TABS[vehicle];
  const [active, setActive] = useState<HelpKey>(tabs[0]);
  const [wingRows, setWingRows] = useField<Row[]>("wing.rows", DEFAULT_ROWS);
  // Sekme ilk açılışta bağlanır, sonra gizlenerek durumu korunur
  const [seen, setSeen] = useState<HelpKey[]>([tabs[0]]);
  // Yazdırmadan önce açılmış bütün sekmeler güncel girdilerle yeniden çözülür
  const [printing, setPrinting] = useState(false);
  const print = async () => {
    setPrinting(true);
    try {
      await settled();
      // Masaüstünde komut, yazdırma penceresi kapanmadan dönebilir: sayfa
      // genişliğindeki yerleşim o pencere kapanana dek korunur
      const closed = new Promise<void>((done) => {
        for (const e of ["afterprint", "pointerdown", "keydown"]) window.addEventListener(e, () => done(), { once: true });
      });
      await printPage();
      if (window.__TAURI_INTERNALS__) await closed;
    } finally {
      setPrinting(false);
    }
  };
  const printRef = useRef(print);
  printRef.current = print;
  const go = (k: HelpKey) => {
    setActive(k);
    setSeen((s) => (s.includes(k) ? s : [...s, k]));
  };
  usePageKeys(tabs, go);
  const [help, setHelp] = useState(false);
  const closeHelp = () => {
    setHelp(false);
    document.querySelector<HTMLElement>(".help-btn")?.focus();
  };
  useEffect(() => {
    const show = () => setHelp(true);
    const to = (e: Event) => {
      const k = (e as CustomEvent<HelpKey>).detail;
      if (tabs.includes(k)) go(k);
    };
    window.addEventListener("gr-help", show);
    window.addEventListener("gr-go", to);
    return () => {
      window.removeEventListener("gr-help", show);
      window.removeEventListener("gr-go", to);
    };
  }, []);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "F1") {
        e.preventDefault();
        setHelp((h) => !h);
        return;
      }
      if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
      const k = e.key.toLowerCase();
      // Arama kutusunda Ctrl+Z yazıyı geri alır, projeyi değil
      if ((k === "z" || k === "y") && (e.target as HTMLElement).matches?.('input[type="search"]')) return;
      if (k === "s") void saveProject();
      else if (k === "p") void printRef.current();
      else if (k === "z" && !e.shiftKey) undo();
      else if (k === "y" || (k === "z" && e.shiftKey)) redo();
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  const panel = (k: HelpKey) => {
    const on = printing || active === k;
    switch (k) {
      case "airfoil":
        return <AirfoilWorkspace t={t} active={on} rows={vehicle === "multirotor" ? undefined : wingRows} setRows={setWingRows} />;
      case "navWing":
        return <WingWorkspace t={t} active={on} rows={wingRows} setRows={setWingRows} />;
      case "navPlane":
        return <PlaneWorkspace t={t} wingRows={wingRows} onWingRows={setWingRows} active={on} />;
      case "navPropulsion":
        return <PropulsionWorkspace t={t} active={on} />;
      case "navPerformance":
        return <PerformanceWorkspace t={t} active={on} />;
      case "navMultirotor":
      case "navLift":
        return <MultirotorWorkspace t={t} vtol={vehicle === "vtol"} active={on} />;
      case "navMission":
        return <MissionWorkspace t={t} vtol={vehicle === "vtol"} active={on} />;
    }
    return null;
  };
  const typeName = VEHICLES.find((x) => x.id === vehicle)!.name;
  // Ad araç tipini zaten söylüyorsa tip yinelenmez ("Sabit kanat 1")
  const named = Object.values(STRINGS).some((s) => meta!.name.toLowerCase().includes(s[typeName].toLowerCase()));
  return (
    <div class={printing ? "module printing" : "module"}>
      <div class="print-head">
        <h1>{meta!.name}</h1>
        <p>
          {t.reportFor}, {t[typeName]}, {new Date().toLocaleDateString(document.documentElement.lang === "tr" ? "tr-TR" : "en-GB", { dateStyle: "long" })}, ΓR-343 {__APP_VERSION__}
        </p>
      </div>
      <header>
        <button onClick={closeProject}>{t.backToStart}</button>
        <input class="project-name" aria-label={t.projectName} size={Math.min(40, Math.max(12, meta!.name.length + 1))} value={meta!.name} onInput={(e) => renameProject(e.currentTarget.value)} />
        {!named && <span>{t[typeName]}</span>}
        <span class="spacer" />
        <button disabled={!canUndo} onClick={undo}>
          {t.undo}
        </button>
        <button disabled={!canRedo} onClick={redo}>
          {t.redo}
        </button>
        <button title={t.printHint} disabled={printing} onClick={() => void print()}>
          {printing ? t.printing : t.printReport}
        </button>
        <button onClick={() => void saveProject()}>
          {t.saveProject}
          {meta!.dirty ? " *" : ""}
        </button>
      </header>
      <div class="module-body">
        <nav class="tabs" aria-label={t.pages}>
          {tabs.map((k, i) => (
            <Fragment key={k}>
              {vehicle !== "multirotor" && GROUP[k] !== GROUP[tabs[i - 1]] && <p>{t[GROUP[k]]}</p>}
              <div class="tab">
                <button aria-current={k === active ? "page" : undefined} onClick={() => go(k)}>
                  {t[k]}
                  {sums.has(k) && <small class={sums.get(k)!.bad ? "bad" : undefined}>{`${sums.get(k)!.text}${k !== active && isOld(k) ? ` (${t.sumOld})` : ""}`}</small>}
                </button>
                {k === active && (
                  <button class="help-btn" title={`${t.helpOpen} (F1)`} aria-label={`${t.helpOpen}: ${t[k]}`} aria-expanded={help} onClick={() => setHelp((h) => !h)}>
                    ?
                  </button>
                )}
              </div>
            </Fragment>
          ))}
        </nav>
        {tabs.map((k) => (
          <div class="tab-panel" key={k} hidden={k !== active} data-key={k} data-title={t[k]} data-seen={seen.includes(k) ? "" : undefined} data-first={k === tabs.find((x) => seen.includes(x)) ? "" : undefined}>
            {seen.includes(k) && panel(k)}
          </div>
        ))}
        {help && <Help t={t} lang={lang} page={active} onClose={closeHelp} />}
      </div>
    </div>
  );
}

/** Beklenmeyen bir çizim hatası boş pencere bırakmasın */
class Guard extends Component<{ t: Strings; children: ComponentChildren }, { failed: boolean }> {
  state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  componentDidCatch(e: unknown) {
    console.error(e);
  }
  render() {
    const { t, children } = this.props;
    if (!this.state.failed) return children;
    return (
      <div class="start">
        <Notice title={t.crashed}>
          <p>{t.crashHelp}</p>
          <div class="btnrow">
            <button class="plain" onClick={() => this.setState({ failed: false })}>
              {t.tryAgain}
            </button>
            <button class="plain" onClick={() => void saveProject()}>
              {t.saveProject}
            </button>
            <button class="plain" onClick={closeProject}>
              {t.backToStart}
            </button>
          </div>
        </Notice>
      </div>
    );
  }
}

/** "Birimler: SI" → "SI": alanın adı zaten "Birimler" */
const unitName = (s: string) => s.slice(s.indexOf(":") + 1).trim();

function Settings({ t, lang, setLang, onClose }: { t: Strings; lang: Lang; setLang: (l: Lang) => void; onClose: () => void }) {
  const [units, setUnits] = useUnits();
  const [theme, setTheme] = useTheme();
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    box.current?.querySelector("select")?.focus();
    const back = document.querySelector<HTMLElement>(".status-btn");
    return () => back?.focus();
  }, []);
  return (
    <div class="settings" ref={box} role="dialog" aria-label={t.settings} onKeyDown={(e) => e.key === "Escape" && onClose()}>
      <h2>{t.settings}</h2>
      <label>
        {t.language}
        <select value={lang} onChange={(e) => setLang((e.currentTarget as HTMLSelectElement).value as Lang)}>
          <option value="en">English</option>
          <option value="tr">Türkçe</option>
        </select>
      </label>
      <label>
        {t.theme}
        <select value={theme} onChange={(e) => setTheme(e.currentTarget.value as Theme)}>
          <option value="light">{t.themeLight}</option>
          <option value="dark">{t.themeDark}</option>
          <option value="system">{t.themeSystem}</option>
        </select>
      </label>
      <label>
        {t.unitSystem}
        <select value={units} onChange={(e) => setUnits(e.currentTarget.value as Units)}>
          <option value="si">{unitName(t.unitsSi)}</option>
          <option value="us">{unitName(t.unitsUs)}</option>
        </select>
      </label>
      <p class="note">{t.unitsNote}</p>
      <button class="link" onClick={() => void openReleases()}>
        {t.checkUpdates}
      </button>
      <p class="note legal">ΓR-343 {__APP_VERSION__} beta, © 2026–2027 <span class="nowrap">BurkaX-0</span>. {t.licenseLine}</p>
      <button onClick={onClose}>{t.close}</button>
    </div>
  );
}

function App() {
  const { meta } = useProject();
  const [units] = useUnits();
  const [lang, setLangState] = useState<Lang>(loadLang);
  const [showSettings, setShowSettings] = useState(false);
  const t = STRINGS[lang];
  const setLang = (l: Lang) => {
    setLangState(l);
    saveLang(l);
    document.documentElement.lang = l;
  };
  return (
    <div class="frame">
      {meta ? (
        <Guard key={meta.id} t={t}>
          <ModuleShell t={t} lang={lang} />
        </Guard>
      ) : (
        <Start t={t} lang={lang} />
      )}
      {showSettings && <Settings t={t} lang={lang} setLang={setLang} onClose={() => setShowSettings(false)} />}
      <footer class="status">
        <span>{units === "us" ? t.unitsUs : t.unitsSi}</span>
        <span>{t.atmosphere}</span>
        <button class="status-btn" aria-expanded={showSettings} onClick={() => setShowSettings((s) => !s)}>{t.settings}</button>
        <span>ΓR-343 {__APP_VERSION__} beta</span>
      </footer>
    </div>
  );
}

document.documentElement.lang = loadLang();

render(<App />, document.getElementById("app")!);
