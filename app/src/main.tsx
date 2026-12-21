import { render } from "preact";
import { useState } from "preact/hooks";
import "./styles.css";
import { FixedWing, Multirotor, Vtol } from "./drawings";
import { Lang, STRINGS, Strings, loadLang, saveLang } from "./i18n";
import { AirfoilWorkspace } from "./airfoil";
import { DEFAULT_ROWS, Row, WingWorkspace } from "./wing";
import { PlaneWorkspace } from "./plane";

type Vehicle = "fixed" | "multirotor" | "vtol";

type Key = keyof Strings;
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

function Start({ t, onOpen }: { t: Strings; onOpen: (v: Vehicle) => void }) {
  return (
    <div class="start">
      <div class="brand">
        <Logo />
        <p>{t.tagline}</p>
      </div>

      <h2>{t.whatDesigning}</h2>
      <div class="vehicles">
        {VEHICLES.map(({ id, name, desc, Drawing }) => (
          <button class="vehicle" key={id} onClick={() => onOpen(id)}>
            <Drawing />
            <strong>{t[name]}</strong>
            <span>{t[desc]}</span>
          </button>
        ))}
      </div>

      <section class="recent">
        <h2>{t.recent}</h2>
        <p>{t.recentEmpty}</p>
      </section>
    </div>
  );
}

type Tab = { key: Key; phase?: number };
const FIXED_TABS: Tab[] = [
  { key: "airfoil" },
  { key: "navWing" },
  { key: "navPlane" },
  { key: "navPropulsion", phase: 5 },
  { key: "navPerformance", phase: 7 },
];

function ModuleShell({ t, vehicle, onBack }: { t: Strings; vehicle: Vehicle; onBack: () => void }) {
  const v = VEHICLES.find((x) => x.id === vehicle)!;
  const tabs = vehicle === "fixed" ? FIXED_TABS : [];
  const [active, setActive] = useState<Key>("airfoil");
  const [wingRows, setWingRows] = useState<Row[]>(DEFAULT_ROWS);
  // Uçak sekmesi ilk açılışta bağlanır, sonra durumu korunur
  const [planeSeen, setPlaneSeen] = useState(false);
  if (active === "navPlane" && !planeSeen) setPlaneSeen(true);
  return (
    <div class="module">
      <header>
        <button onClick={onBack}>{t.backToStart}</button>
        <strong>{t[v.name]}</strong>
      </header>
      {tabs.length ? (
        <div class="module-body">
          <nav class="tabs">
            {tabs.map((tab, i) => (
              <button key={tab.key} disabled={!!tab.phase} aria-current={tab.key === active ? "page" : undefined} onClick={() => setActive(tab.key)}>
                {t[tab.key]}
                {tab.phase && <small>{t.phase} {tab.phase}</small>}
              </button>
            ))}
          </nav>
          {/* Sekmeler arası geçişte durum korunsun: ikisi de bağlı, biri gizli */}
          <div class="tab-panel" hidden={active !== "airfoil"}>
            <AirfoilWorkspace t={t} />
          </div>
          <div class="tab-panel" hidden={active !== "navWing"}>
            <WingWorkspace t={t} rows={wingRows} setRows={setWingRows} />
          </div>
          <div class="tab-panel" hidden={active !== "navPlane"}>
            {planeSeen && wingRows.length > 1 && <PlaneWorkspace t={t} wingRows={wingRows} onWingRows={setWingRows} />}
          </div>
        </div>
      ) : (
        <main class="placeholder">{t.underConstruction}</main>
      )}
    </div>
  );
}

function Settings({ t, lang, setLang, onClose }: { t: Strings; lang: Lang; setLang: (l: Lang) => void; onClose: () => void }) {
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
      <button onClick={onClose}>{t.close}</button>
    </div>
  );
}

function App() {
  const [vehicle, setVehicle] = useState<Vehicle | null>(null);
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
      {vehicle ? <ModuleShell t={t} vehicle={vehicle} onBack={() => setVehicle(null)} /> : <Start t={t} onOpen={setVehicle} />}
      {showSettings && <Settings t={t} lang={lang} setLang={setLang} onClose={() => setShowSettings(false)} />}
      <footer class="status">
        <span>{t.units}</span>
        <span>{t.atmosphere}</span>
        <button class="status-btn" onClick={() => setShowSettings((s) => !s)}>{t.settings}</button>
        <span>ΓR-343 0.1.0</span>
      </footer>
    </div>
  );
}

document.documentElement.lang = loadLang();

render(<App />, document.getElementById("app")!);
