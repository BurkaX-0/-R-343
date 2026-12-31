import { render } from "preact";
import { useEffect, useState } from "preact/hooks";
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
import { closeProject, forget, newProject, openProjectText, openRecent, Recent, recents, redo, renameProject, saveProject, undo, useField, useProject, Vehicle } from "./project";
import { Units, useUnits } from "./unitsys";

// Çevrilebilir düz metin anahtarları (sayı alan işlevler hariç)
type Key = { [K in keyof Strings]: Strings[K] extends string ? K : never }[keyof Strings];

const RELEASES = "https://github.com/BurkaX-0/-R-343/releases";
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
    <svg viewBox="0 0 236 64" role="img" aria-label="ΓR-343">
      <path d="M4 6h34v9H14v43H4z" fill="var(--ink)" />
      <text x="44" y="58" fill="var(--ink)" font-size="70" font-weight="700" font-family="var(--font)" letter-spacing="-1">
        R-343
      </text>
    </svg>
  );
}

function Start({ t, lang }: { t: Strings; lang: Lang }) {
  const [list, setList] = useState<Recent[]>(recents);
  const [error, setError] = useState(false);
  const open = async (e: Event) => {
    const input = e.currentTarget as HTMLInputElement;
    const f = input.files?.[0];
    if (f) setError(!openProjectText(await f.text()));
    input.value = "";
  };
  return (
    <div class="start">
      <div class="brand">
        <Logo />
        <p>{t.tagline}</p>
      </div>

      <h2>{t.whatDesigning}</h2>
      <div class="vehicles">
        {VEHICLES.map(({ id, name, desc, Drawing }) => (
          <button class="vehicle" key={id} onClick={() => newProject(id, `${t[name]} ${list.filter((r) => r.vehicle === id).length + 1}`)}>
            <Drawing />
            <strong>{t[name]}</strong>
            <span>{t[desc]}</span>
          </button>
        ))}
      </div>

      <section class="recent">
        <h2>{t.recent}</h2>
        {list.length === 0 && <p>{t.recentEmpty}</p>}
        {list.length > 0 && (
          <ul>
            {list.map((r) => (
              <li key={r.id}>
                <button class="link" onClick={() => openRecent(r)}>
                  {r.name}
                </button>
                <span>{t[VEHICLES.find((v) => v.id === r.vehicle)!.name]}</span>
                <span>{new Date(r.at).toLocaleString(lang === "tr" ? "tr-TR" : "en-GB", { dateStyle: "medium", timeStyle: "short" })}</span>
                <button
                  class="link"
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
        {error && <p class="error">{t.projectInvalid}</p>}
      </section>
    </div>
  );
}

const TABS: Record<Vehicle, Key[]> = {
  fixed: ["airfoil", "navWing", "navPlane", "navPropulsion", "navPerformance", "navMission"],
  multirotor: ["navMultirotor", "airfoil"],
  vtol: ["airfoil", "navWing", "navPlane", "navLift", "navPropulsion", "navPerformance", "navMission"],
};

function ModuleShell({ t }: { t: Strings }) {
  const { meta, canUndo, canRedo } = useProject();
  const vehicle = meta!.vehicle;
  const tabs = TABS[vehicle];
  const [active, setActive] = useState<Key>(tabs[0]);
  const [wingRows, setWingRows] = useField<Row[]>("wing.rows", DEFAULT_ROWS);
  // Sekme ilk açılışta bağlanır, sonra gizlenerek durumu korunur
  const [seen, setSeen] = useState<Key[]>([tabs[0]]);
  const go = (k: Key) => {
    setActive(k);
    setSeen((s) => (s.includes(k) ? s : [...s, k]));
  };
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
      const k = e.key.toLowerCase();
      if (k === "s") void saveProject();
      else if (k === "z" && !e.shiftKey) undo();
      else if (k === "y" || (k === "z" && e.shiftKey)) redo();
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  const panel = (k: Key) => {
    switch (k) {
      case "airfoil":
        return <AirfoilWorkspace t={t} />;
      case "navWing":
        return <WingWorkspace t={t} rows={wingRows} setRows={setWingRows} />;
      case "navPlane":
        return <PlaneWorkspace t={t} wingRows={wingRows} onWingRows={setWingRows} active={active === k} />;
      case "navPropulsion":
        return <PropulsionWorkspace t={t} active={active === k} />;
      case "navPerformance":
        return <PerformanceWorkspace t={t} active={active === k} />;
      case "navMultirotor":
      case "navLift":
        return <MultirotorWorkspace t={t} vtol={vehicle === "vtol"} active={active === k} />;
      case "navMission":
        return <MissionWorkspace t={t} vtol={vehicle === "vtol"} active={active === k} />;
    }
    return null;
  };
  return (
    <div class="module">
      <div class="print-head">
        <h1>{meta!.name}</h1>
        <p>
          {t.reportFor}, {t[VEHICLES.find((x) => x.id === vehicle)!.name]}, {new Date().toLocaleDateString(document.documentElement.lang === "tr" ? "tr-TR" : "en-GB", { dateStyle: "long" })}, ΓR-343 {__APP_VERSION__}
        </p>
      </div>
      <header>
        <button onClick={closeProject}>{t.backToStart}</button>
        <input class="project-name" aria-label={t.projectName} value={meta!.name} onInput={(e) => renameProject(e.currentTarget.value)} />
        <span>{t[VEHICLES.find((x) => x.id === vehicle)!.name]}</span>
        <span class="spacer" />
        <button disabled={!canUndo} onClick={undo}>
          {t.undo}
        </button>
        <button disabled={!canRedo} onClick={redo}>
          {t.redo}
        </button>
        <button onClick={printPage}>{t.printReport}</button>
        <button onClick={() => void saveProject()}>
          {t.saveProject}
          {meta!.dirty ? " *" : ""}
        </button>
      </header>
      <div class="module-body">
        <nav class="tabs">
          {tabs.map((k) => (
            <button key={k} aria-current={k === active ? "page" : undefined} onClick={() => go(k)}>
              {t[k]}
            </button>
          ))}
        </nav>
        {tabs.map((k) => (
          <div class="tab-panel" key={k} hidden={k !== active} data-title={t[k]} data-seen={seen.includes(k) ? "" : undefined} data-first={k === tabs.find((x) => seen.includes(x)) ? "" : undefined}>
            {seen.includes(k) && panel(k)}
          </div>
        ))}
      </div>
    </div>
  );
}

function Settings({ t, lang, setLang, onClose }: { t: Strings; lang: Lang; setLang: (l: Lang) => void; onClose: () => void }) {
  const [units, setUnits] = useUnits();
  return (
    <div class="settings" role="dialog" aria-label={t.settings}>
      <h2>{t.settings}</h2>
      <label>
        {t.language}
        <select value={lang} onChange={(e) => setLang((e.currentTarget as HTMLSelectElement).value as Lang)}>
          <option value="en">English</option>
          <option value="tr">Türkçe</option>
        </select>
      </label>
      <label>
        {t.unitSystem}
        <select value={units} onChange={(e) => setUnits(e.currentTarget.value as Units)}>
          <option value="si">{t.unitsSi}</option>
          <option value="us">{t.unitsUs}</option>
        </select>
      </label>
      <p class="note">{t.unitsNote}</p>
      <button class="link" onClick={() => void openReleases()}>
        {t.checkUpdates}
      </button>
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
      {meta ? <ModuleShell key={meta.id} t={t} /> : <Start t={t} lang={lang} />}
      {showSettings && <Settings t={t} lang={lang} setLang={setLang} onClose={() => setShowSettings(false)} />}
      <footer class="status">
        <span>{units === "us" ? t.unitsUs : t.unitsSi}</span>
        <span>{t.atmosphere}</span>
        <button class="status-btn" onClick={() => setShowSettings((s) => !s)}>{t.settings}</button>
        <span>ΓR-343 {__APP_VERSION__}</span>
      </footer>
    </div>
  );
}

document.documentElement.lang = loadLang();

render(<App />, document.getElementById("app")!);
