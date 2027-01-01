// Çekirdekten gelen İngilizce iletileri arayüz diline çevirir. "@anahtar"
// biçimindekiler arayüzün kendi metinleridir. Tanınmayan ileti olduğu gibi kalır.
import { Strings } from "./i18n";
import { inUnits, Quantity } from "./unitsys";

const NAMES: Record<string, string> = {
  "CL max": "CL max",
  CD0: "CD0",
  "ESC current [A]": "ESC akımı [A]",
  "ESC resistance [mΩ]": "ESC direnci [mΩ]",
  "avionics power [W]": "Aviyonik gücü [W]",
  "bank angle": "Yatış açısı [°]",
  "battery reserve": "Batarya yedeği (oran)",
  "battery temperature": "Batarya sıcaklığı [°C]",
  "blade width factor": "Pala genişlik çarpanı",
  "calibration power": "Test noktası gücü [W]",
  "calibration rpm": "Test noktası devri [dev/dak]",
  "calibration thrust": "Test noktası itkisi [N]",
  "cell capacity [Ah]": "Hücre kapasitesi [Ah]",
  "cell resistance [mΩ]": "Hücre direnci [mΩ]",
  diameter: "Pervane çapı [in]",
  "discharge rating [C]": "Sürekli deşarj [C]",
  "drag area [m²]": "Sürükleme alanı [m²]",
  "gear ratio": "Dişli oranı",
  headwind: "Karşı rüzgâr [m/s]",
  "height [m]": "Yükseklik [m]",
  "motor Kv": "Motor Kv",
  "motor current limit [A]": "Motor akım sınırı [A]",
  "motor mass [g]": "Motor kütlesi [g]",
  "motor resistance [mΩ]": "Sargı direnci [mΩ]",
  "negative load factor": "Yük sınırı −",
  "positive load factor": "Yük sınırı +",
  "no-load current [A]": "Boşta akım [A]",
  "no-load voltage [V]": "Boşta gerilim [V]",
  "phase speed [m/s]": "Faz hızı [m/s]",
  "phase time [s]": "Faz süresi [s]",
  "vertical speed [m/s]": "Dikey hız [m/s]",
  "propeller diameter [in]": "Pervane çapı [in]",
  "propeller pitch [in]": "Pervane hatvesi [in]",
  "rolling friction": "Yuvarlanma sürtünmesi",
  "rotor spacing/diameter": "Rotor aralığı / çap",
  rpm: "Devir [dev/dak]",
  "span efficiency e": "Oswald verimi e",
  speed: "Hız [m/s]",
  "speed range": "Hız aralığı [m/s]",
  "stopped rotor drag area": "Duran rotorların sürükleme alanı [m²]",
  "take-off mass [kg]": "Kalkış kütlesi [kg]",
  "wing area [m²]": "Kanat alanı [m²]",
  "wing span [m]": "Kanat açıklığı [m]",
  "minimum thrust/weight": "En az T/W",
  "ground CL": "Yerdeki CL",
  "hand launch speed": "Elle atış hızı [m/s]",
  "gust speed": "Hamle (gust) hızı [m/s]",
  altitude: "İrtifa",
  "altitude or temperature": "İrtifa ya da sıcaklık",
  "dihedral or twist": "Dihedral ya da burulma",
  "surface position or incidence": "Yüzey konumu ya da montaj açısı",
  sideslip: "Yan kayma",
  scale: "Kalınlık ya da kamber",
};

// Alanı başka birimle gösterilen girdiler: ileti de alandaki birimle yazılır
const SHOWN: Record<string, [Quantity, number?]> = {
  "calibration thrust": ["gram", 1 / 0.00980665],
  "motor mass [g]": ["gram"],
  "take-off mass [kg]": ["mass"],
  "drag area [m²]": ["area"],
  "stopped rotor drag area": ["area"],
  "wing area [m²]": ["area"],
  "wing span [m]": ["len"],
  "battery temperature": ["temp"],
  "height [m]": ["alt"],
  "vertical speed [m/s]": ["climb"],
  "phase speed [m/s]": ["speed"],
  "gust speed": ["speed"],
  "hand launch speed": ["speed"],
  headwind: ["speed"],
  speed: ["speed"],
  "speed range": ["speed"],
};

const LIST: [RegExp, string][] = [
  [/^invalid arguments/, "Girilen değerlerden biri okunamadı. Alanları denetleyin."],
  [/^pitch\/diameter must/, "Hatve/çap oranı en çok 2 olabilir."],
  [/^blade count must/, "Pala sayısı 1 ile 8 arası olmalı."],
  [/^motor count must/, "Motor sayısı 1 ile 32 arası olmalı."],
  [/^cells in series/, "Seri hücre 1–60, paralel hücre 1–100 olmalı."],
  [/^blade geometry needs/, "Pala geometrisi en az 3 satır ister: r/R  c/R  β°."],
  [/^performance table needs/, "Performans tablosu en az 3 satır ister: J  CT  CP."],
  [/^the static test point/, "Durağan test noktası bu palayla elde edilemiyor; devir, itki ve ölçüyü denetleyin."],
  [/^a coaxial layout/, "Eş eksenli dizilim için rotor sayısı çift olmalı."],
  [/^drag polar needs/, "Sürükleme poları, tutunma kaybından önce en az 3 geçerli nokta ister."],
  [/^the viscous solution did not converge/, "Bu açıda çözüm yakınsamadı. Yakın bir açı ya da daha çok panel deneyin."],
  [/^Reynolds number below 1000/, "Reynolds sayısı 1000'in altında: veteri ya da hızı artırın."],
  [/^chord must be 0/, "Veter 0–100 m, hız 0–250 m/s arasında olmalı."],
  [/^angle of attack out of range/, "Hücum açısı ±30° içinde olmalı."],
  [/^the battery cannot supply/, "Batarya tam gazda bu motor ve pervaneyi besleyemiyor. Daha yüksek kapasite ya da C değeri ya da daha küçük pervane kullanın."],
  [/^largest diameter is below/, "En büyük pervane en küçüğünden küçük."],
  [/^1 to 60 mission phases/, "Görev 1 ile 60 arası faz içerebilir."],
  [/^climb rate must be below/, "Dikey hız uçuş hızından küçük olmalı."],
  [/^flap deflection/, "Flap açısı ±45° içinde olmalı."],
  [/^chord must be positive/, "Veter pozitif olmalı."],
  [/^too many panels/, "Panel sayısı çok yüksek; veter ya da açıklık panellerini azaltın."],
  [/^too many (sections|points)/, "Bölüm, nokta ya da açı sayısı çok yüksek."],
  [/^singular/, "Geometri çözülemiyor: veteri 0 olan bir bölüm ya da çakışan yüzey ya da nokta olabilir."],
  [/^control surface out of range/, "Kumanda yüzeyi sınır dışında: menteşe 0,05–0,98, açıklık 0–1, sapma ±40°."],
  [/^(profile drag|viscous analysis) needs an airfoil/, "Profil sürüklemesi için her bölüme bir profil girin."],
  [/^extra drag area/, "Ek sürükleme alanı negatif olamaz; girişim %0–100 olmalı."],
  [/^fuselage length/, "Gövde ölçüleri pozitif, uzunluk en büyük ölçü olmalı."],
  [/^moments of inertia/, "Atalet momentleri pozitif olmalı."],
  [/^ground height/, "Yerden yükseklik pozitif olmalı."],
  [/^too few points/, "Dosyada yeterli koordinat yok."],
  [/^consecutive duplicate/, "Koordinatlarda art arda aynı nokta var."],
  [/^parse error: NACA/, "NACA tanımı 4 ya da 5 rakam olmalı (ör. 2412, 23012)."],
  [/^parse error: hinge/, "Menteşe x/c 0,05 ile 0,98 arasında olmalı."],
  [/^parse error/, "Dosya profil koordinatı olarak okunamadı."],
  [/^unsupported: .*reflexed/, "Refleks kamberli 5 haneli NACA profilleri desteklenmiyor."],
  [/^(Failed to fetch|NetworkError)/, "Hesap sunucusuna ulaşılamıyor."],
];
const LIST_EN: [RegExp, string][] = [
  [/^invalid arguments/, "One of the entered values could not be read. Check the fields."],
  [/^Failed to fetch/, "The calculation server cannot be reached."],
  [/^parse error: NACA/, "Enter 4 or 5 digits for the NACA designation (for example 2412 or 23012)."],
  [/^parse error: hinge/, "Hinge x/c must be between 0.05 and 0.98."],
  [/^parse error/, "The file could not be read as airfoil coordinates."],
  [/^too few points/, "The file does not contain enough coordinates."],
  [/^singular/, "The geometry cannot be solved: a section may have zero chord, or surfaces or points may overlap."],
  [/^the viscous solution did not converge/, "No converged solution at this angle. Try a nearby angle or more panels."],
  [/^the battery cannot supply/, "The battery cannot supply this motor and propeller at full throttle. Use more capacity, a higher C rating or a smaller propeller."],
];
const WING: Record<string, [string, string]> = {
  TooFewSections: ["at least two sections are needed.", "en az iki bölüm gerekir."],
  NotIncreasing: ["y must increase from root to tip.", "y kökten uca doğru artmalı."],
  RootNotAtZero: ["the first section must be at y = 0.", "ilk bölüm y = 0'da olmalı."],
  BadChord: ["chords must be positive.", "veterler pozitif olmalı."],
};

export function apiError(t: Strings, raw: string, tr = document.documentElement.lang === "tr"): string {
  const m = raw.replace(/^Error: /, "");
  if (m.startsWith("@")) return (t as unknown as Record<string, string>)[m.slice(1)] ?? m;
  const wing = /^invalid (?:wing|surface (.+?)): (\w+)/.exec(m);
  if (wing && WING[wing[2]]) {
    const s = wing[1] === "htail" ? t.surfHtail : wing[1] === "fin" ? t.surfFin : t.navWing;
    return `${s}: ${WING[wing[2]][tr ? 1 : 0]}`;
  }
  const lib = /^airfoil not in library: (.*)$/.exec(m);
  if (lib) return t.notInLibrary(lib[1]);
  const pol = /^no converged polar points for airfoil (?:naca:|lib:)?(.*)$/.exec(m);
  if (pol) return t.noPolarFor(pol[1]);
  for (const [re, text] of tr ? LIST : LIST_EN) if (re.test(m)) return text;
  const r = /^(.+?) out of range(?: \((.+)\))?(?:: (.+))?$/.exec(m);
  if (r) {
    let name = tr ? (NAMES[r[1]] ?? (/^Mach/.test(r[1]) ? "Mach sayısı" : /^Reynolds/.test(r[1]) ? "Reynolds sayısı" : r[1])) : r[1];
    let [, , range = "", val = ""] = r;
    const lim = /^(-?[\d.]+)–(-?[\d.]+)(?: m\/s)?$/.exec(range);
    const pct = r[1] === "battery reserve";
    const shown = SHOWN[r[1]];
    if (lim && (pct || shown)) {
      const [q, k = 1] = shown ?? ["len"];
      const f = (s: string) => String(+(pct ? Number(s) * 100 : inUnits(q, Number(s) * k)[0]).toPrecision(4));
      range = `${f(lim[1])}–${f(lim[2])}`;
      if (val && Number.isFinite(Number(val))) val = f(val);
      name = `${name.replace(/ [[(][^[(]*[\])]$/, "")} [${pct ? "%" : inUnits(q, 0)[1]}]`;
    }
    const neg = (s: string) => s.replace(/-/g, "−");
    val = val && val !== "NaN" ? neg(val) : "";
    if (tr) return `${name} sınır dışında${val && ` (${val})`}${range ? `; ${neg(range)} arası olmalı` : ""}.`;
    return `${name.charAt(0).toUpperCase() + name.slice(1)} out of range${range && ` (${neg(range)})`}${val && `: ${val}`}`;
  }
  return m.charAt(0).toUpperCase() + m.slice(1);
}
