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
  /** Sol menüdeki kısa sonuç ne gösterir */
  menu: string;
}

const en: Record<HelpKey, Page> = {
  airfoil: {
    what: "Analyses a single airfoil: pressure, boundary layer, lift and drag.",
    menu: "The airfoil being analysed.",
    steps: [
      "Choose the airfoil: a NACA designation, the library or a .dat file.",
      "Set the Reynolds number. If you do not know it, open “Calculate from chord, speed and altitude” and press “Use this Re”.",
      "Enter an angle of attack and read “Operating point”.",
      "For stall and best glide, set an angle range and press “Compute polar”.",
    ],
    right: [
      "Use “Viscous”. “Inviscid” gives no drag and no stall.",
      "The Reynolds number matters most. For a small UAV it is usually 100,000 to 500,000. A new project starts at 1,000,000: change it.",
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
    menu: "Span and aspect ratio (AR).",
    steps: [
      "Enter the sections of the half wing from root to tip, or fill them with “Planform wizard”.",
      "Write an airfoil for every section: 2412 for a NACA airfoil (digits only), clarky or e387 for a library airfoil.",
      "Choose the method. “Speed” appears with the methods that include profile drag.",
      "Set the angle range and compare the curves.",
    ],
    right: [
      "For stall and maximum lift choose “Nonlinear lifting line (LLT)”. It suits wings with little sweep.",
      "For a swept wing choose “VLM + profile drag”.",
      "“VLM, inviscid” is fast, but its drag is only the induced part: do not use it for glide ratio. A new project starts with it.",
      "y is measured from the centre line, so the last y is half the span.",
      "Speed and mass on this page are its own. The Aircraft page has separate “Flight speed” and “Take-off mass” fields.",
    ],
    read: [
      "Where the local cl reaches the local Cl max, stall begins. It should begin near the root, not at the ailerons.",
      "Compared with wind-tunnel tests, lift slope is 2–8 % high and CL max 2–19 % high.",
    ],
  },
  navPlane: {
    what: "Checks balance, stability and controls of the complete aircraft.",
    menu: "Static margin.",
    steps: [
      "Finish the Wing page first: the main wing comes from there.",
      "Enter the tail surfaces and the fuselage.",
      "Enter “Take-off mass”, “Flight speed” and “CG / moment reference x”, measured back from the root leading edge of the wing.",
      "Look at the static margin, then at level flight with elevator.",
    ],
    right: [
      "Enter your real CG. Left empty, it is placed at 25 % of the mean chord and the static margin is not your aircraft's.",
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
    menu: "Thrust and motor current at full throttle, standing still.",
    steps: [
      "Enter the propeller diameter, pitch and blade type.",
      "Copy Kv, winding resistance and no-load current from the motor's data sheet, and enter its mass and current limit.",
      "Enter the battery: cells in series, cell capacity and continuous discharge.",
      "Check the warnings at full throttle, then the throttle table.",
    ],
    right: [
      "Pick the real blade type. Sizes measured at UIUC are typically within 3 %, others about 6–8 %.",
      "If you have a thrust-stand test, open “Measured data for this propeller” and enter it. Nothing improves the result more.",
      "Check the units: 0.08 Ω is 80 mΩ, and 5000 mAh is 5 Ah.",
      "“Speed for the table” 0 means standing still. For cruise, enter the cruise speed.",
    ],
    read: [
      "Full throttle uses a full battery; the table uses a half-used one, so its numbers are lower.",
      "Motor temperature is a rough estimate (±20 °C).",
    ],
  },
  navPerformance: {
    what: "Combines the aircraft and the propulsion: speeds, climb, endurance, take-off and loads.",
    menu: "Stall speed to top speed.",
    steps: [
      "Finish the Aircraft and Propulsion pages first.",
      "Leave “Aerodynamics” on “From the Aircraft page”.",
      "Enter the take-off mass and the conditions.",
      "Fill in the take-off and load fields if you need them.",
    ],
    right: [
      "Mass is the total: battery and payload included.",
      "Enter landing gear and antennas under “Extra drag area” on the Aircraft page, otherwise top speed is too high.",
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
    menu: "Total time and battery left.",
    steps: [
      "Finish the Aircraft and Propulsion pages (for VTOL, Lift system too).",
      "Change the phases to match your flight, in order, and enter time, speed and height.",
      "Read the battery left at the end and the warnings.",
    ],
    right: [
      "Keep “Battery reserve” at 20 % or more.",
      "Airspeed must be above the stall speed shown under the results.",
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
    menu: "Hover time and thrust-to-weight (T/W).",
    steps: [
      "Enter the take-off mass and the number of rotors.",
      "Enter the propeller, motor and ESC.",
      "Enter the battery and the avionics power.",
      "Check hover time, T/W and the warnings. “Find propeller and Kv” suggests better combinations.",
    ],
    right: [
      "Weigh the ready-to-fly vehicle. Mass has the largest effect on hover time.",
      "“Rotors (all)” counts every motor. For a coaxial X8 enter 8 and tick “Coaxial pairs”.",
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
    menu: "Hover time and thrust-to-weight (T/W).",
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
    menu: "İncelenen profil.",
    steps: [
      "Profili seçin: NACA numarası, kütüphane ya da .dat dosyası.",
      "Reynolds sayısını girin. Bilmiyorsanız “Veter, hız ve irtifadan hesapla”yı açıp “Bu Re'yi kullan”a basın.",
      "Hücum açısını girip “Çalışma noktası”nı okuyun.",
      "Tutunma kaybı ve en iyi süzülüş için açı aralığını girip “Polar hesapla”ya basın.",
    ],
    right: [
      "“Viskoz” seçili olsun. “Viskoz olmayan” sürükleme ve tutunma kaybı vermez.",
      "En önemli girdi Reynolds sayısıdır. Küçük İHA'da genellikle 100.000–500.000 arasıdır. Yeni proje 1.000.000 ile açılır; değiştirin.",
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
    menu: "Açıklık ve en-boy oranı (AR).",
    steps: [
      "Yarım kanadın bölümlerini kökten uca girin ya da “Planform sihirbazı” ile doldurun.",
      "Her bölüme bir profil yazın: NACA için yalnız rakamlar (2412), kütüphane için clarky ya da e387 gibi.",
      "Yöntemi seçin. “Hız” alanı, profil sürüklemesini hesaba katan yöntemlerde görünür.",
      "Açı aralığını girip eğrileri karşılaştırın.",
    ],
    right: [
      "Tutunma kaybı ve en büyük taşıma için “Doğrusal olmayan taşıma çizgisi (LLT)” seçin. Az oklu kanada uygundur.",
      "Oklu kanatta “VLM + profil sürüklemesi”ni seçin.",
      "“VLM, viskoz olmayan” hızlıdır ama yalnız indüklenmiş sürüklemeyi verir; süzülüş oranı için kullanmayın. Yeni proje bununla açılır.",
      "y, orta çizgiden ölçülür: son y değeri açıklığın yarısıdır.",
      "Buradaki hız ve kütle yalnız bu sayfa içindir. Uçak sayfasında ayrıca “Uçuş hızı” ve “Kalkış kütlesi” vardır.",
    ],
    read: [
      "Yerel cl, yerel Cl max'a ulaştığı yerde tutunma kaybı başlar. Kanatçıklarda değil, köke yakın başlaması istenir.",
      "Rüzgâr tüneline göre taşıma eğimi %2–8, CL max %2–19 fazla çıkar.",
    ],
  },
  navPlane: {
    what: "Uçağın bütününde dengeyi, kararlılığı ve kumandaları denetler.",
    menu: "Statik pay.",
    steps: [
      "Önce Kanat sayfasını bitirin; ana kanat oradan gelir.",
      "Kuyruk yüzeylerini ve gövdeyi girin.",
      "“Kalkış kütlesi”, “Uçuş hızı” ve “Ağırlık merkezi / moment ref. x” alanlarını girin. x, kanat kökünün hücum kenarından geriye ölçülür.",
      "Önce statik paya, sonra irtifa dümeniyle düz uçuşa bakın.",
    ],
    right: [
      "Gerçek ağırlık merkezinizi girin. Boş bırakılırsa ortalama veterin %25'ine konur ve statik pay sizin uçağınıza ait olmaz.",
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
    menu: "Dururken tam gaz itkisi ve motor akımı.",
    steps: [
      "Pervanenin çapını, hatvesini ve pala tipini girin.",
      "Kv, sargı direnci ve boşta akımı motorun veri sayfasından alın; kütlesini ve akım sınırını da girin.",
      "Bataryayı girin: seri hücre sayısı, hücre kapasitesi ve sürekli deşarj.",
      "Önce tam gaz uyarılarına, sonra gaz tablosuna bakın.",
    ],
    right: [
      "Gerçek pala tipini seçin. UIUC'de ölçülmüş boyutlarda fark genellikle %3'ün altında, diğerlerinde %6–8 dolayındadır.",
      "İtki standı ölçümünüz varsa “Bu pervanenin ölçülmüş verisi”ni açıp girin. Sonucu en çok bu iyileştirir.",
      "Birimlere dikkat edin: 0,08 Ω = 80 mΩ, 5000 mAh = 5 Ah.",
      "“Tablo hızı” 0 ise uçak duruyordur. Seyir için seyir hızını girin.",
    ],
    read: [
      "Tam gaz sonucu dolu bataryayla, tablo yarı kullanılmış bataryayladır; bu yüzden tablodaki değerler daha düşüktür.",
      "Motor sıcaklığı kaba bir kestirimdir (±20 °C).",
    ],
  },
  navPerformance: {
    what: "Uçakla itkiyi birleştirir: hızlar, tırmanma, havada kalış, kalkış ve yükler.",
    menu: "Tutunma kaybı hızından azami hıza.",
    steps: [
      "Önce Uçak ve İtki sayfalarını bitirin.",
      "“Aerodinamik” alanında “Uçak sayfasından” seçili kalsın.",
      "Kalkış kütlesini ve koşulları girin.",
      "Gerekiyorsa kalkış ve yük alanlarını doldurun.",
    ],
    right: [
      "Kütle toplamdır: batarya ve faydalı yük içinde olmalı.",
      "İniş takımı ve antenleri Uçak sayfasındaki “Ek sürükleme alanı”na girin; yoksa azami hız fazla çıkar.",
      "“Elle gir” seçiliyse küçük İHA'da CD0 genellikle 0,025–0,05 arasıdır.",
      "Sürtünme: asfaltta 0,02, kısa çimde 0,045.",
    ],
    read: ["İtki ve sürükleme eğrilerinin kesiştiği yer azami hızdır.", "Uçuşu tutunma kaybı hızının en az %20–30 üstünde planlayın."],
  },
  navMission: {
    what: "Görevi faz faz uçurur ve bataryanın yetip yetmediğini gösterir.",
    menu: "Toplam süre ve kalan batarya.",
    steps: [
      "Uçak ve İtki sayfalarını bitirin (VTOL'da Kaldırma sistemi de).",
      "Fazları kendi uçuşunuza göre sırayla düzenleyin; süre, hız ve yüksekliği girin.",
      "Sonda kalan bataryaya ve uyarılara bakın.",
    ],
    right: [
      "“Batarya yedeği” en az %20 olsun.",
      "Hava hızı, sonuçların altında yazan tutunma kaybı hızının üstünde olmalı.",
      "VTOL'da duran rotorların ve kolların sürükleme alanını girin; seyri çok etkiler.",
      "Aviyonik gücünü girin; uzun uçuşta fark eder.",
    ],
    read: ["Yapılamayan faz, nedeniyle birlikte yazılır; sonraki fazlar hesaplanmaz.", "Rüzgâr hesaba katılmaz; onun için ayrıca pay bırakın."],
  },
  navMultirotor: {
    what: "Multirotorun askısını, uçuş süresini, menzilini ve itki/ağırlık oranını hesaplar.",
    menu: "Askı süresi ve itki/ağırlık (T/W).",
    steps: [
      "Kalkış kütlesini ve rotor sayısını girin.",
      "Pervane, motor ve ESC'yi girin.",
      "Bataryayı ve aviyonik gücünü girin.",
      "Askı süresine, T/W'ye ve uyarılara bakın. “Pervane ve Kv bul” daha iyi eşleşmeler önerir.",
    ],
    right: [
      "Uçuşa hazır aracı tartın. Askı süresini en çok kütle etkiler.",
      "“Rotor sayısı (toplam)” bütün motorları kapsar. Eş eksenli X8 için 8 girip “Eş eksenli çiftler”i işaretleyin.",
      "Tek bir durağan itki ölçümü askı sonucunu çok iyileştirir; “Bu pervanenin ölçülmüş verisi”ne girin.",
      "Kamera, telsiz ve uçuş bilgisayarını “Aviyonik gücü”ne ekleyin.",
    ],
    read: ["T/W 2 ve üstü iyi kumanda sağlar. Askıda %40–60 gaz sağlıklıdır.", "Ölçüm girilmemişse uçuş süresinde yaklaşık −%10 ile +%18 fark bekleyin."],
  },
  navLift: {
    what: "VTOL'u askıda taşıyan rotorları hesaplar.",
    menu: "Askı süresi ve itki/ağırlık (T/W).",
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
  const close = useRef(onClose);
  close.current = onClose;
  useEffect(() => {
    const el = box.current;
    el?.focus();
    // Odak girdi alanındayken de Escape kapatır; ayarlar ve dolu arama kutusu önce gelir
    const onKey = (e: KeyboardEvent) => {
      const from = e.target as HTMLElement;
      if (e.key !== "Escape" || e.defaultPrevented || from.closest?.(".settings") || ((from as HTMLInputElement).type === "search" && (from as HTMLInputElement).value)) return;
      close.current();
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
      // F1 ile kapatılınca odak kaybolmasın
      if (el?.contains(document.activeElement)) document.querySelector<HTMLElement>(".help-btn")?.focus();
    };
  }, []);
  useEffect(() => void box.current?.scrollTo(0, 0), [page]);
  return (
    <aside class="help" ref={box} tabIndex={-1} aria-label={`${t.help}: ${t[page]}`}>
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
      <h3>{t.helpMenu}</h3>
      <ul>
        <li>{p.menu}</li>
        <li>{t.helpOld}</li>
      </ul>
      <h3>{t.helpKeys}</h3>
      <ul>
        <li>{t.keysPage}</li>
        <li>{t.keysHelp}</li>
        <li>{t.keysFile}</li>
      </ul>
    </aside>
  );
}
