import { render } from "preact";
import { useState } from "preact/hooks";
import "./styles.css";
import { FixedWing, Multirotor, Vtol } from "./drawings";

type Vehicle = "fixed" | "multirotor" | "vtol";

const VEHICLES: { id: Vehicle; name: string; desc: string; Drawing: () => preact.JSX.Element }[] = [
  {
    id: "fixed",
    name: "Sabit kanat",
    desc: "Profil, kanat ve uçak analizi; stabilite ve itki ile uçuş performansı.",
    Drawing: FixedWing,
  },
  {
    id: "multirotor",
    name: "Multirotor",
    desc: "Motor, pervane ve batarya eşleştirme; uçuş süresi ve itki/ağırlık.",
    Drawing: Multirotor,
  },
  {
    id: "vtol",
    name: "VTOL",
    desc: "Dikey kalkış, geçiş ve seyir; görev boyunca enerji bütçesi.",
    Drawing: Vtol,
  },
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

function Start({ onOpen }: { onOpen: (v: Vehicle) => void }) {
  return (
    <div class="start">
      <div class="brand">
        <Logo />
        <p>Kanat, pervane ve itki sistemi analizi.</p>
      </div>

      <h2>Ne tasarlıyorsun?</h2>
      <div class="vehicles">
        {VEHICLES.map(({ id, name, desc, Drawing }) => (
          <button class="vehicle" key={id} onClick={() => onOpen(id)}>
            <Drawing />
            <strong>{name}</strong>
            <span>{desc}</span>
          </button>
        ))}
      </div>

      <section class="recent">
        <h2>Son projeler</h2>
        <p>Henüz kayıtlı proje yok. Bir araç tipi seçerek yeni proje başlat.</p>
      </section>
    </div>
  );
}

function ModuleShell({ vehicle, onBack }: { vehicle: Vehicle; onBack: () => void }) {
  const v = VEHICLES.find((x) => x.id === vehicle)!;
  return (
    <div class="module">
      <header>
        <button onClick={onBack}>Giriş ekranı</button>
        <strong>{v.name}</strong>
      </header>
      <main>Bu modül yapım aşamasında. Profil analizi Faz 2'de eklenecek.</main>
    </div>
  );
}

function App() {
  const [vehicle, setVehicle] = useState<Vehicle | null>(null);
  return (
    <div class="frame">
      {vehicle ? <ModuleShell vehicle={vehicle} onBack={() => setVehicle(null)} /> : <Start onOpen={setVehicle} />}
      <footer class="status">
        <span>Birimler: SI</span>
        <span>Atmosfer: ISA, deniz seviyesi</span>
        <span>ΓR-343 0.1.0</span>
      </footer>
    </div>
  );
}

render(<App />, document.getElementById("app")!);
