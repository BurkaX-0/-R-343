// Sayfa yardımı: her sekme için kullanım sırası, doğru sonuç için seçimler ve
// sonucun nasıl okunacağı. Metindeki alan adları i18n.ts'deki adlarla aynı olmalı.
import { useEffect, useRef } from "preact/hooks";
import { Lang, Strings } from "./i18n";

export type HelpKey = "airfoil" | "navWing" | "navPlane" | "navPropulsion" | "navPerformance" | "navMission" | "navMultirotor" | "navLift";
interface Page {
  what: string;
  steps: string[];
  right: string[];
  read: string[];
}

const en: Record<HelpKey, Page> = {
  airfoil: {
    what: "Analyses a single airfoil: pressure, boundary layer, lift and drag.",
    steps: [
      "Choose the airfoil: a NACA designation, the library or a .dat file.",
      "Set the Reynolds number. If you do not know it, use “Calculate from chord, speed and altitude”.",
      "Enter an angle of attack and read the operating point.",
      "For stall and best glide, set an angle range and press “Compute polar”.",
    ],
    right: [
      "Use “Viscous”. “Inviscid” gives no drag and no stall.",
      "The Reynolds number matters most. For a small UAV it is usually 100,000 to 500,000, not millions.",
      "Keep Ncrit at 9 for a smooth surface in calm air. Use 5 to 7 for rough surfaces or turbulent air.",
      "Run the polar up to 15–18° so that stall is inside the range.",
    ],
    read: [
      "Cl max is usually a few percent high; on thin airfoils such as NACA 0009 it can be 25 % high.",
      "The airfoil chosen here does not change the wing. Type its name in the Airfoil column of the Wing page.",
    ],
  },
  navWing: {
    what: "Calculates the lift, drag and span loading of the wing alone.",
    steps: [
      "Enter the sections of the half wing from root to tip, or fill them with “Planform wizard”.",
      "Write an airfoil for every section: 2412 for NACA, e387 for a library airfoil.",
      "Choose the method and enter the flight speed.",
      "Set the angle range and compare the curves.",
    ],
    right: [
      "For stall and maximum lift choose “Nonlinear lifting line (LLT)”. It suits wings with little sweep.",
      "For a swept wing choose “VLM + profile drag”.",
      "“VLM, inviscid” is fast, but its drag is only the induced part: do not use it for glide ratio.",
      "y is measured from the centre line, so the last y is half the span.",
    ],
    read: [
      "Where the local cl reaches the local Cl max, stall begins. It should begin near the root, not at the ailerons.",
      "Compared with wind-tunnel tests, lift slope is 2–8 % high and CL max 2–19 % high.",
    ],
  },
  navPlane: {
    what: "Checks balance, stability and controls of the complete aircraft.",
    steps: [
      "Finish the Wing page first: the main wing comes from there.",
      "Enter the tail surfaces and the fuselage.",
      "Enter the mass and the CG position, measured from the root leading edge of the wing.",
      "Look at the static margin, then at level flight with elevator.",
    ],
    right: [
      "Enter your real CG. Left empty, it is chosen automatically and the stability result is not your aircraft's.",
      "Turn on “Add profile drag” before you read drag or required power.",
      "Enter the fuselage too: it reduces stability.",
      "For dynamic modes, moments of inertia from CAD are better than the estimate.",
    ],
    read: [
      "A static margin of 5–15 % suits most model aircraft. Below 0 the aircraft is unstable; far above 20 % it feels nose-heavy.",
      "If level flight needs a large elevator angle, change the CG or the tail incidence.",
    ],
  },
  navPropulsion: {
    what: "Matches the propeller, motor, ESC and battery of the forward propulsion.",
    steps: [
      "Enter the propeller diameter, pitch and blade type.",
      "Copy Kv, winding resistance and no-load current from the motor's data sheet.",
      "Enter the battery: cells in series, capacity and discharge rating.",
      "Check the warnings at full throttle, then the throttle table.",
    ],
    right: [
      "Pick the real blade type. Sizes measured at UIUC are typically within 3 %, others about 6–8 %.",
      "If you have a thrust-stand test, open “Measured data for this propeller” and enter it. Nothing improves the result more.",
      "Data sheets give resistance in mΩ or Ω: 0.08 Ω is 80 mΩ.",
      "“Speed for the table” 0 means standing still. For cruise, enter the cruise speed.",
    ],
    read: [
      "Full throttle uses a full battery; the table uses a half-used one, so its numbers are lower.",
      "Motor temperature is a rough estimate (±20 °C).",
    ],
  },
  navPerformance: {
    what: "Combines the aircraft and the propulsion: speeds, climb, endurance, take-off and loads.",
    steps: [
      "Finish the Aircraft and Propulsion pages first.",
      "Leave “Aerodynamics” on “From the Aircraft tab”.",
      "Enter the take-off mass and the conditions.",
      "Fill in the take-off and load fields if you need them.",
    ],
    right: [
      "Mass is the total: battery and payload included.",
      "Enter landing gear and antennas as extra drag on the Aircraft page, otherwise top speed is too high.",
      "For “Enter by hand”, CD0 is usually 0.025–0.05 on a small UAV.",
      "Use 0.02 friction on a paved runway and 0.045 on short grass.",
    ],
    read: [
      "Where the thrust and drag curves cross is the top speed.",
      "Plan the flight at least 20–30 % above the stall speed.",
    ],
  },
  navMission: {
    what: "Flies the mission phase by phase and shows whether the battery is enough.",
    steps: [
      "Finish the Aircraft and Propulsion pages (for VTOL, Lift system too).",
      "Add the phases in flight order and enter time, speed and height.",
      "Read the battery left at the end and the warnings.",
    ],
    right: [
      "Keep “Battery reserve” at 20 % or more.",
      "Cruise speed must be above the stall speed shown on the Performance page.",
      "For VTOL, enter the drag area of the stopped rotors and booms: it strongly affects cruise.",
      "Enter the avionics power; on long flights it matters.",
    ],
    read: [
      "The phase that fails is named with the reason; later phases are not calculated.",
      "Wind is not included: leave extra battery for it.",
    ],
  },
  navMultirotor: {
    what: "Calculates hover, flight time, range and thrust-to-weight of a multirotor.",
    steps: [
      "Enter the take-off mass and the number of rotors.",
      "Enter the propeller, motor and ESC.",
      "Enter the battery and the avionics power.",
      "Check hover time, T/W and the warnings. “Find propeller and Kv” suggests better combinations.",
    ],
    right: [
      "Weigh the ready-to-fly vehicle. Mass has the largest effect on hover time.",
      "“Rotors (all)” counts every motor: 8 for a coaxial X8.",
      "One static thrust test makes the hover result much better: enter it under “Measured data for this propeller”.",
      "Camera, radio and flight computer go into “Avionics power”.",
    ],
    read: [
      "T/W 2 or more gives good control. Hover throttle of 40–60 % is healthy.",
      "Without a test, expect flight time within about −10 % to +18 %.",
    ],
  },
  navLift: {
    what: "Calculates the rotors that lift the VTOL in hover.",
    steps: [
      "Enter the take-off mass; it is shared with the Aircraft page.",
      "Enter the number of lift rotors, their propeller, motor and ESC.",
      "Check T/W and the hover warnings.",
      "Continue with Propulsion for forward flight, then Mission.",
    ],
    right: [
      "The battery is shared with forward propulsion: enter the whole pack.",
      "Aim for T/W of at least 1.5, preferably 2, for gusts during transition.",
      "Enter a static thrust test if you have one.",
    ],
    read: ["Hover is short in a VTOL mission but uses a lot of power: check battery current and voltage here.", "Energy for the whole flight is on the Mission page."],
  },
};

const tr: Record<HelpKey, Page> = {
  airfoil: {
    what: "Tek bir kanat profilini inceler: basınç, sınır tabakası, taşıma ve sürükleme.",
    steps: [
      "Profili seçin: NACA numarası, kütüphane ya da .dat dosyası.",
      "Reynolds sayısını girin. Bilmiyorsanız “Veter, hız ve irtifadan hesapla”yı kullanın.",
      "Hücum açısını girip çalışma noktasını okuyun.",
      "Tutunma kaybı ve en iyi süzülüş için açı aralığını girip poları hesaplatın.",
    ],
    right: [
      "“Viskoz” seçili olsun. “Viskoz olmayan” sürükleme ve tutunma kaybı vermez.",
      "En önemli girdi Reynolds sayısıdır. Küçük İHA'da genellikle 100.000–500.000 arasıdır, milyonlar değil.",
      "Pürüzsüz yüzey ve sakin hava için Ncrit 9 kalsın. Pürüzlü yüzeyde ya da türbülanslı havada 5–7 girin.",
      "Poları 15–18°'ye kadar çözdürün; tutunma kaybı aralığın içinde kalsın.",
    ],
    read: [
      "Cl max genellikle yüzde birkaç fazla çıkar; NACA 0009 gibi ince profillerde %25 fazla olabilir.",
      "Burada seçtiğiniz profil kanadı değiştirmez. Adını Kanat sayfasındaki Profil sütununa yazın.",
    ],
  },
  navWing: {
    what: "Yalnız kanadın taşımasını, sürüklemesini ve açıklık boyunca yükünü hesaplar.",
    steps: [
      "Yarım kanadın bölümlerini kökten uca girin ya da planform sihirbazıyla doldurun.",
      "Her bölüme bir profil yazın: NACA için 2412, kütüphane profili için e387 gibi.",
      "Yöntemi seçin ve uçuş hızını girin.",
      "Açı aralığını girip eğrileri karşılaştırın.",
    ],
    right: [
      "Tutunma kaybı ve en büyük taşıma için doğrusal olmayan taşıma çizgisini (LLT) seçin. Az oklu kanada uygundur.",
      "Oklu kanatta “VLM + profil sürüklemesi”ni seçin.",
      "Viskoz olmayan VLM hızlıdır ama yalnız indüklenmiş sürüklemeyi verir; süzülüş oranı için kullanmayın.",
      "y, orta çizgiden ölçülür: son y değeri açıklığın yarısıdır.",
    ],
    read: [
      "Yerel cl, yerel Cl max'a ulaştığı yerde tutunma kaybı başlar. Kanatçıklarda değil, köke yakın başlaması istenir.",
      "Rüzgâr tüneline göre taşıma eğimi %2–8, CL max %2–19 fazla çıkar.",
    ],
  },
  navPlane: {
    what: "Uçağın bütününde dengeyi, kararlılığı ve kumandaları denetler.",
    steps: [
      "Önce Kanat sayfasını bitirin; ana kanat oradan gelir.",
      "Kuyruk yüzeylerini ve gövdeyi girin.",
      "Kütleyi ve ağırlık merkezini girin. Konum, kanat kökünün hücum kenarından ölçülür.",
      "Önce statik paya, sonra irtifa dümeniyle düz uçuşa bakın.",
    ],
    right: [
      "Gerçek ağırlık merkezinizi girin. Boş bırakılırsa otomatik seçilir ve kararlılık sonucu sizin uçağınıza ait olmaz.",
      "Sürükleme ya da gereken gücü okumadan önce “Profil sürüklemesini ekle”yi açın.",
      "Gövdeyi de girin; kararlılığı azaltır.",
      "Dinamik modlar için CAD'den aldığınız atalet momentleri kestirimden iyidir.",
    ],
    read: [
      "Model uçakların çoğuna %5–15 statik pay uygundur. 0'ın altında uçak kararsızdır, %20'nin çok üstünde burnu ağır davranır.",
      "Düz uçuş büyük irtifa dümeni açısı istiyorsa ağırlık merkezini ya da kuyruk açısını değiştirin.",
    ],
  },
  navPropulsion: {
    what: "İleri itkinin pervane, motor, ESC ve bataryasını eşleştirir.",
    steps: [
      "Pervanenin çapını, hatvesini ve pala tipini girin.",
      "Kv, sargı direnci ve boşta akımı motorun veri sayfasından alın.",
      "Bataryayı girin: seri hücre sayısı, kapasite ve deşarj değeri.",
      "Önce tam gaz uyarılarına, sonra gaz tablosuna bakın.",
    ],
    right: [
      "Gerçek pala tipini seçin. UIUC'de ölçülmüş boyutlarda fark genellikle %3'ün altında, diğerlerinde %6–8 dolayındadır.",
      "İtki standı ölçümünüz varsa “Bu pervanenin ölçülmüş verisi”ni açıp girin. Sonucu en çok bu iyileştirir.",
      "Veri sayfası direnci mΩ ya da Ω verebilir: 0,08 Ω = 80 mΩ.",
      "Tablo hızı 0 ise uçak duruyordur. Seyir için seyir hızını girin.",
    ],
    read: [
      "Tam gaz sonucu dolu bataryayla, tablo yarı kullanılmış bataryayladır; bu yüzden tablodaki değerler daha düşüktür.",
      "Motor sıcaklığı kaba bir kestirimdir (±20 °C).",
    ],
  },
  navPerformance: {
    what: "Uçakla itkiyi birleştirir: hızlar, tırmanma, havada kalış, kalkış ve yükler.",
    steps: [
      "Önce Uçak ve İtki sayfalarını bitirin.",
      "Aerodinamik değerler Uçak sekmesinden gelsin.",
      "Kalkış kütlesini ve koşulları girin.",
      "Gerekiyorsa kalkış ve yük alanlarını doldurun.",
    ],
    right: [
      "Kütle toplamdır: batarya ve faydalı yük içinde olmalı.",
      "İniş takımı ve antenleri Uçak sayfasında ek sürükleme olarak girin; yoksa azami hız fazla çıkar.",
      "Elle giriyorsanız küçük İHA'da CD0 genellikle 0,025–0,05 arasıdır.",
      "Sürtünme: asfaltta 0,02, kısa çimde 0,045.",
    ],
    read: ["İtki ve sürükleme eğrilerinin kesiştiği yer azami hızdır.", "Uçuşu tutunma kaybı hızının en az %20–30 üstünde planlayın."],
  },
  navMission: {
    what: "Görevi faz faz uçurur ve bataryanın yetip yetmediğini gösterir.",
    steps: [
      "Uçak ve İtki sayfalarını bitirin (VTOL'da Kaldırma sistemi de).",
      "Fazları uçuş sırasıyla ekleyin; süre, hız ve yüksekliği girin.",
      "Sonda kalan bataryaya ve uyarılara bakın.",
    ],
    right: [
      "Batarya yedeği en az %20 olsun.",
      "Seyir hızı, Performans sayfasındaki tutunma kaybı hızının üstünde olmalı.",
      "VTOL'da duran rotorların ve kolların sürükleme alanını girin; seyri çok etkiler.",
      "Aviyonik gücünü girin; uzun uçuşta fark eder.",
    ],
    read: ["Yapılamayan faz, nedeniyle birlikte yazılır; sonraki fazlar hesaplanmaz.", "Rüzgâr hesaba katılmaz; onun için ayrıca pay bırakın."],
  },
  navMultirotor: {
    what: "Multirotorun askısını, uçuş süresini, menzilini ve itki/ağırlık oranını hesaplar.",
    steps: [
      "Kalkış kütlesini ve rotor sayısını girin.",
      "Pervane, motor ve ESC'yi girin.",
      "Bataryayı ve aviyonik gücünü girin.",
      "Askı süresine, T/W'ye ve uyarılara bakın. Pervane ve Kv arama daha iyi eşleşmeler önerir.",
    ],
    right: [
      "Uçuşa hazır aracı tartın. Askı süresini en çok kütle etkiler.",
      "Rotor sayısına bütün motorlar girer: eş eksenli X8 için 8.",
      "Tek bir durağan itki ölçümü askı sonucunu çok iyileştirir; “Bu pervanenin ölçülmüş verisi”ne girin.",
      "Kamera, telsiz ve uçuş bilgisayarını aviyonik gücüne ekleyin.",
    ],
    read: ["T/W 2 ve üstü iyi kumanda sağlar. Askıda %40–60 gaz sağlıklıdır.", "Ölçüm girilmemişse uçuş süresinde yaklaşık −%10 ile +%18 fark bekleyin."],
  },
  navLift: {
    what: "VTOL'u askıda taşıyan rotorları hesaplar.",
    steps: [
      "Kalkış kütlesini girin; Uçak sayfasıyla ortaktır.",
      "Kaldırma rotorlarının sayısını, pervanesini, motorunu ve ESC'sini girin.",
      "T/W'ye ve askı uyarılarına bakın.",
      "İleri uçuş için İtki, sonra Görev sayfasına geçin.",
    ],
    right: [
      "Batarya ileri itkiyle ortaktır; paketin tamamını girin.",
      "Geçişteki hamleler için T/W en az 1,5, tercihen 2 olsun.",
      "Durağan itki ölçümünüz varsa girin.",
    ],
    read: ["VTOL görevinde askı kısadır ama çok güç çeker; batarya akımına ve gerilimine burada bakın.", "Bütün uçuşun enerjisi Görev sayfasındadır."],
  },
};

export function Help({ t, lang, page, onClose }: { t: Strings; lang: Lang; page: HelpKey; onClose: () => void }) {
  const p = (lang === "tr" ? tr : en)[page];
  const box = useRef<HTMLElement>(null);
  useEffect(() => box.current?.focus(), []);
  useEffect(() => void box.current?.scrollTo(0, 0), [page]);
  return (
    <aside class="help" ref={box} tabIndex={-1} aria-label={`${t.help}: ${t[page]}`} onKeyDown={(e) => e.key === "Escape" && onClose()}>
      <div class="help-head">
        <h2>{t[page]}</h2>
        <button class="plain" onClick={onClose}>
          {t.close}
        </button>
      </div>
      <p>{p.what}</p>
      <h3>{t.helpSteps}</h3>
      <ol>
        {p.steps.map((s) => (
          <li key={s}>{s}</li>
        ))}
      </ol>
      <h3>{t.helpRight}</h3>
      <ul>
        {p.right.map((s) => (
          <li key={s}>{s}</li>
        ))}
      </ul>
      <h3>{t.helpRead}</h3>
      <ul>
        {p.read.map((s) => (
          <li key={s}>{s}</li>
        ))}
      </ul>
    </aside>
  );
}
