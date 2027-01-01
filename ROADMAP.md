# Roadmap / Yol haritası

No dates are promised. Ideas and priorities change with feedback: [open an issue](https://github.com/BurkaX-0/GR-343/issues/new/choose).
Tarih sözü verilmez. Fikirler ve öncelikler geri bildirime göre değişir: [bildirim açın](https://github.com/BurkaX-0/GR-343/issues/new/choose).

| | English | Türkçe |
|---|---|---|
| **Next version** | Grouped side menu with live results, dark appearance, portable zip for Windows | Canlı sonuçlu gruplu yan menü, koyu görünüm, Windows için taşınabilir zip |
| **Accuracy** | More thrust-stand, hover and flight measurements; lift slope (2–8 % high) and CL max of wings with thick roots (up to 19 % high) | Daha çok itki standı, askı ve uçuş ölçümü; taşıma eğimi (%2–8 fazla) ve kalın köklü kanatta CL max (%19'a dek fazla) |
| **Known gaps** | Highly cambered airfoils (E423, S1223, FX 63-137) below Re 100,000; propellers larger than 19 in | Re 100.000'in altında çok kamburlu profiller (E423, S1223, FX 63-137); 19 inçten büyük pervaneler |
| **Ideas, not started** | Inverse airfoil design, 3D panel method, tilt-rotor | Ters profil tasarımı, 3B panel yöntemi, tilt-rotor |
| **Not planned for now** | Ice and droplet simulation, structural analysis | Buz ve su damlacığı benzetimi, yapısal analiz |

What is already released is in [CHANGELOG.md](CHANGELOG.md). / Yayımlananlar: [CHANGELOG.md](CHANGELOG.md).

<details>
<summary>Development log (Turkish) / Geliştirme günlüğü</summary>

Aşağıdakiler geliştirme sırasında tutulan notlardır; ilk plan ve eski ölçümler de içinde. Güncel doğruluk değerleri README'dedir.

## İlk plan (2026)

Aerodinamik ve elektrikli itki hesabını birleştiren, masaüstü öncelikli analiz uygulaması. Web sitesi yalnızca tanıtım + indirme linki.

## Teknoloji kararı
- **Masaüstü:** Tauri (küçük kurulum, Windows/macOS/Linux)
- **Arayüz:** TypeScript + Preact; grafikler ve 3B görünüm kendi SVG/canvas çizimleri
- **Çözücü çekirdeği:** Rust (hızlı, bellek güvenli, Tauri ile doğal); her çözücü ayrı modül + birim testleri
- **Doğrulama:** Her çözücü için referans veri seti (XFOIL, UIUC tünel verisi, analitik çözümler) ve otomatik karşılaştırma testleri. Hata payı raporlanır.

## Boyut bütçesi (hedef: yükleyici < 10 MB)
- Tauri, Windows'taki hazır WebView2'yi kullanır; tarayıcı motoru pakete girmez (Electron ~150 MB'a karşı birkaç MB)
- Rust derleme profili: `opt-level="z"`, `lto=true`, `codegen-units=1`, `strip=true`, `panic="abort"`
- Grafik: Plotly (~3,5 MB) yerine **uPlot** (~50 KB); 3D: Three.js yalnızca kullanılan parçalar (tree-shaking)
- Veritabanları (profil, pervane, motor) pakete gömülmez: ilk kullanımda isteğe bağlı indirilir, sıkıştırılmış saklanır
- UPX gibi sıkıştırıcılar kullanılmaz (antivirüs yanlış alarmı riski)
- Her CI derlemesinde boyut ölçülür; bütçe aşılırsa derleme uyarı verir

## Aşamalar

### Faz 0: Altyapı
- Repo, Tauri iskeleti, CI (otomatik test + derleme)
- Birim sistemi (SI ⇄ imperial), proje dosya formatı (kaydet/aç, geri al/yinele)
- Doğrulama çerçevesi (referans veri → test → rapor)

### Faz 1: Giriş ekranı
- Seçim: **Sabit kanat** / **Multirotor (dron)** / **VTOL**
- Son projeler, yeni proje sihirbazı

### Faz 2: Profil (airfoil) modülü
- [x] NACA 4/5 üretici (dik = resmi tanım, düşey = XFOIL uyumlu), Selig/Lednicer .dat, normalize, yeniden panelleme
- [x] Viskoz olmayan lineer vorteks çözücü + küt firar kenarı paneli. XFOIL 6.99 ile: ΔCl ≤ 0.0007, ΔCm ≤ 0.0002, ΔCp ≤ 0.008; Joukowski tam çözümü < %0.5
- [x] Sınır tabakası kapanışları + eᴺ geçiş + gecikme denklemi; doğrudan yürütücü. Blasius θ %1, Hiemenz %2, Howarth ayrılma %3, XFOIL düz levha Cd farkı %2.6
- [x] Viskoz–viskoz olmayan bağlaşım (Newton, iz dahil), polar taraması (sürekli başlatma + yedek stratejiler). XFOIL ile (NACA 0012/2412, Re 1e6, α 0–8°): ΔCd ≤ %1.7, ΔCl ≤ 0.007, Δxtr ≤ 0.003
- [x] Sivri TE yakınsaması, 12× hız (seyrek-önce sütun sıralaması + vektörleşen LU): ~0.2 s/nokta
- [ ] AÇIK: sivri TE'de düşük/yüksek α Cl farkı XFOIL'e göre 0.02–0.036 (Cd ve geçiş uyumlu)
- [x] Doğrulama turu: Cdf XFOIL döküm integraliyle %0.2 (XFOIL polar "CDp" = basınç integrali, CD−CDF değil); durma noktası salınımı giderildi; düşük Re (1e5, 3e5) NACA 2412/4415 XFOIL'e Cd %2.1, Cl ≤0.017
- [x] HATA DÜZELTİLDİ: yakınsama kriteri sönümlenmiş adıma bakıyordu (sahte "yakınsadı"); artık adım + artık birlikte. Tüm doğrulama testleri yeni kriterle de geçiyor
- [x] Akım fonksiyonu (ψ, Dirichlet) panel formülasyonuna geçildi: XFOIL ile ΔCp ≤ 0.0002, ΔCl ≤ 0.0006. İnce firar kenarlı E387 (Re 2e5/3e5) artık yakınsıyor: XFOIL'e Cd %0.5, Cl ≤ 0.004
- [x] Polar düzgünlük denetimi: komşularından sapan nokta (yanlış çözüm dalı) komşu çözümden yeniden başlatılır; tek nokta analizi de komşu açılarla doğrulanır
- [x] E387 / NASA TM-4062 tünel karşılaştırması: Cd −%6…−10, Cl +%5 (α=4°), +%15 (α=0°); XFOIL'in kendisiyle aynı sapma
- [x] Kütüphane sağlamlık taraması (218 profil × α 0/4/8°, Re 1e6): ilk durumda %27'si en az bir açıda yakınsamıyordu
- [x] Yedek strateji: laminer ayrılmada ters modlu ilk yürütme (Hk hedefi XFOIL MRCHUE gibi; ue bilinmeyen), yarılamalı adım, Newton'da δ* ve ue ayrı sınırları. Yalnızca varsayılan yol başarısızsa devreye girer (doğrulanmış durumlar değişmez)
- [x] Sahte çözüm denetimi: iz başında testere dişi ue → yakınsamış sayılmaz. MH121 α 0–4°: Cl XFOIL'e ≤0.03, Cd %1 (α≤2°)
- [x] Tarama (sahte çözüm denetimiyle): 218 profilin 68'inde en az bir sorunlu açı; 654 noktanın %21'i ya yakınsamıyor ya da sahte dal olarak reddediliyor. Önceki "58 profil" sayısı sahte çözümleri doğru saydığı için iyimserdi
- [x] İz düğümlerinde doğrusal kaynaklı hız (yarım panel, XFOIL PSWLIN fikri; formül sayısal integralle 1e-6 doğrulandı). Firar kenarına en yakın iz düğümü ortalamada kaldı (profil γ'sı iz panellerini sabit şiddetli görür). Doğrulama sonuçları değişmedi
- [x] Geçiş sürekliliği yedek stratejisi: zorlanmış geçişle çöz → serbest geçişe dön. S1223 α 4/8° artık çözülüyor (α 4°: xtr XFOIL'le uyumlu, Cl %6 düşük)
- [x] Tarama ilerlemesi (218 profil × 3 açı, Re 1e6, kalibre mod): sorunlu nokta %21.1 → %18.8 (iz) → %11.8 (geçiş sürekliliği)
- [ ] AÇIK: S1223 α 0° yakınsamıyor, α 4° Cl −%6 (firar kenarı ayrılması bizde biraz geniş). FX 63-158 yakınsamıyor. Kalibre modda E818 yakınsamıyor (XFOIL modunda α 0/2/4° yakınsıyor)
- [ ] AÇIK: hücum kenarı yakınında geçiş XFOIL'den geride (MH121 α 3°: 0.60/0.18; FX 63-158 α 0°: 0.41/0.12). θ, H, ue aynı; aynı DAMPL; panel sayısına duyarsız. XFOIL'in kendi döküm durumları üzerinde DAMPL'ı yay uzunluğu boyunca entegre etmek de N≈7.6 veriyor (<9) → XFOIL geçiş kontrolünde (TRCHEK2) çözülmemiş ek bir mekanizma var. AXSET karesel ortalaması denendi, gidermedi
- [x] FX 63-158 artık yakınsıyor (geçiş sürekliliği): α 4°/8° Cl XFOIL'e −0.04/−0.03
- [ ] Rüzgâr tüneli: Ladson TM-4074 (NACA 0012, Re 6e6, sargı kum şeridi) Cd −%3…−30, Cl +0.004…+0.14 (α↑); kaba şerit pürüzlülüğü modellenmiyor → temiz veri gerekli (E387 TM-4062)
- [x] Viskoz analiz arayüzde: Re/Ncrit/zorlanmış geçiş/model, Re hesaplayıcı (kiriş-hız-irtifa), Cp viskoz+viskoz olmayan, sınır tabakası grafikleri (Cf, H, θ, δ*, ue), polar (Cl–α, Cl–Cd, Cm–α, Cl/Cd–α), çoklu polar, CSV
- [x] Sağlamlık: 4 profil × 17 açı (−4…12°) varsayılan geometride hepsi yakınsıyor (test)
- [x] Profil kütüphanesi gömülü: UIUC veritabanının 2174 profili (airfoiltools ile aynı küme), 655 KB; ad/başlık araması, kalınlık filtresi. Tümü ayrıştırılıp panel çözümüyle denetlendi (lift eğimi ince profil kuramına %12 içinde; sapanlar gerçek aşırı kamburlu profiller)
- [x] Ayrıştırıcı düzeltmesi: 4 sayılı parametre satırı koordinat sanılıyordu (TASOPT dosyaları çöküyordu); NaN girdi reddi
- [x] Profil düzenleme: kalınlık/kamber ölçekleme (XFOIL TFAC gibi; 0012×1.5 = 0018, fark <2e-4), firar kenarı flapı (XFOIL GDES FLAP ile viskoz olmayan Cl: 5° 0.3716/0.3715, 10° 0.7413/0.7413), arayüzde hedef %'ler
- [x] Polar özeti: Cl_max/α, stall aralıkta mı (uyarı), Cd_min, (Cl/Cd)_max, dCl/dα, α₀, Cm₀ (NACA 0012 Re 1e6: eğim 0.107/°, α₀=0); çoklu Re ile tek seferde polar (";" ile)
- [x] Mach (sıkıştırılabilirlik), XFOIL ile aynı model: Kármán–Tsien Cp/kuvvet (viskoz olmayan: M 0.3–0.6'da XFOIL'e ΔCl, ΔCm ≤ 0.0001); sınır tabakasında KT kenar hızı, yerel M², yoğunluk, viskozite, Hk(M), Whitfield H*, Coles Cf/Fc, H**, momentumda (H+2−M²). Viskoz NACA 2412 Re 1e6, M 0.3/0.5, α 0–6°: Cd %1.4, xtr 0.007, Cl 0.01 içinde (test). Cp* çizgisi ve sesüstü uyarısı; Re hesaplayıcısı Mach'ı da verir. Sınır: M ≤ 0.8, şok modellenmez
- İnviskid panel yöntemi (lineer vorteks), viskoz sınır tabakası + eᴺ geçiş, viskoz-inviskid etkileşim
- Polar üretimi (α, Re, Mach, Ncrit taraması), Cp ve sınır tabakası grafikleri
- XFLR5 sorunlarına çözüm: yakınsamama tespiti ve otomatik kurtarma, stall bölgesi uyarıları
- ✅ Doğrulama: XFOIL ve tünel verisiyle karşılaştırma

### Faz 3: Kanat ve uçak geometrisi + aerodinamik
- [x] Kanat geometrisi: yarı kanat bölümleri (y, veter, HK kaçıklığı, dihedral, burulma, profil: NACA / kütüphane), referans değerler (alan, açıklık, AR, MAC ve konumu, ¼ veter oku; yamuk kanatta analitikle birebir)
- [x] VLM (halka girdap, kamburlu yüzey, Trefftz düzleminde indüklenmiş sürükleme, θ-ortası değerlendirme): eliptik kanatta e = 0.9996; AeroSandbox VLM'e CL %0.05, CDi %0.1–2.2 (yakın alan / Trefftz farkı); NACA 4412 kanatta α₀ ince profil kuramına (−4.15°) yakınsıyor; Cm %2
- [x] Arayüz: bölüm tablosu, planform (MAC, moment referansı), bağımlılıksız 3D görünüm (ΔCp renkli, sürükle/klavye ile döndürme), CL–α, CL–CDi, Cm–α, e–α, eliptik referanslı açıklık yük dağılımı
- [x] Profil polar tabloları: her bölüm profili için kanadın Re aralığını kapsayan 1–3 Re'de viskoz polar (α −6…18°), önbellekli; α'ya / stall öncesi dalda Cl'ye göre ara değer, Re'de log ara değer
- [x] Doğrusal olmayan taşıma çizgisi (Newton; dar uç şeritlerinde basit yineleme salınıyordu): ideal polarla eliptik kanatta Prandtl'a %1, dikdörtgen AR 8'de Glauert'e (CLα 4.84/4.86, e 0.937) uyumlu; gerçek polarla stall sonrası dahil yakınsıyor
- [x] VLM + profil sürüklemesi (XFLR5 gibi): şerit cl → polardan cd; cl > yerel Cl max şeritleri tutunma kaybı olarak işaretlenir
- [x] Arayüz: yöntem seçimi, hız/irtifa/Ncrit/model, toplam CD, L/D, CL max (LLT; aralık sonu uyarısı), tutunma kaybı başlangıcı, açıklıkta yerel Cl max çizgisi ve stall işaretleri
- [ ] Rüzgâr tüneli verisiyle kanat doğrulaması (NACA raporları: dikdörtgen/sivrilen kanat CL–α, CLmax)
- [ ] Kuyruk, gövde, çoklu yüzey; stabilite
- Çok bölmeli kanat (kiriş, ok açısı, dihedral, burulma), yatay/dikey kuyruk, gövde
- Çözücüler: LLT (doğrusal olmayan), VLM, 3D panel
- 3D görünüm: Cp dağılımı, iz, ağırlık merkezi, nötr nokta
- Statik stabilite: nötr nokta, statik marj, trim
- ✅ Doğrulama: eliptik kanat analitik çözümü, yayınlanmış VLM/tünel verisi

### Faz 4: Dinamik stabilite ve kontrol
- Stabilite türevleri, modlar (fugoid, kısa periyot, dutch roll, spiral, roll), kontrol yüzeyi etkinliği

### Faz 5: İtki sistemi çekirdeği (eCalc tarafı)
- Motor modeli (Kv, Rm, I0, sıcaklık), ESC, batarya (iç direnç, deşarj eğrisi, sıcaklık)
- Pervane: BEMT + ölçüm verisi (UIUC/APC), kendi veritabanımız (kopya veri yok)
- Isınma/aşırı akım uyarıları

### Faz 6: Multirotor modülü
- Hover/maksimum itki, uçuş süresi, menzil, itki/ağırlık, verim haritaları, uyarılar

### Faz 7: Sabit kanat performansı
- Faz 3 sürüklemesi + Faz 5 itkisi birlikte: maks. hız, tırmanma, menzil/dayanıklılık, kalkış mesafesi, uçuş zarfı

### Faz 8: VTOL birleşik analiz
- Hover + geçiş + seyir, görev profili ve enerji bütçesi

### Faz 9: Çıktılar
- Rapor (PDF), CSV, profil DXF/DAT (SolidWorks'e aktarım), Türkçe/İngilizce arayüz

### Faz 10: Yayın
- Windows yükleyici, otomatik güncelleme, tanıtım sitesi + indirme linki

## Çalışma kuralı
Her faz küçük görevlere bölünür → önce test → kod → doğrulama → commit. Bir faz doğrulanmadan bir sonrakine geçilmez.

### Faz 3: kanat sekmesi tamamlandı (2026-12-21)
- Yan kayma β (VLM, yakın alan CY/Cl/Cn; AeroSandbox ile Cl %0,7, Cn %1), yer etkisi (ayna görüntü; McCormick ile h/b 0,1–0,3 uyumlu)
- Kütle → seviye uçuş hızı, ağırlık merkezi/moment referansı girişi, basınç merkezi
- Eğilme momenti ve yerel Re dağılımı grafikleri
- Planform sihirbazı (açıklık, kök veteri, sivrilme, ¼ veter ok açısı, dihedral, uç burulması)
- CSV dışa aktarma, kanat JSON kaydet/aç
- Açık: rüzgâr tüneli doğrulaması (NACA TR-460 / TP-3151 tabloları çıkarılamadı): ölçülmüş veri gerekli; CY ≈ %8 sapma (iz yönü)

### Faz 4: tam uçak (başladı, 2026-12-21)
- Çok yüzeyli VLM: kanat + yatay kuyruk + dikey kuyruk tek sistemde (kanat aşağı sapması dahil)
- Dikey kuyruk–yatay kuyruk birleşimi: kök/uç kenarı ana yüzeyin orta çizgisine oturtulur (aksi hâlde sistem neredeyse tekil, sonuç ağa göre zıplıyordu)
- Doğrulama (AeroSandbox 4.2.10 VLM): CL %0,15, CDi %2,7, CLα %0,1, nötr nokta MAC'ın %0,5'i, CYβ %0,2, Clβ %3,8, Cnβ %2,4
- Denge açısı/CL/hız, statik pay, kararsızlık uyarıları; Uçak sekmesi
- Sıradaki: kumanda yüzeyleri (irtifa dümeni ile denge), viskoz sürükleme, gövde, dinamik kararlılık modları

### 0.9.0 (2027-01-01)
- [x] Profil sürüklemesi hatası: stall sonrası Cl dalgalanması (1.31/1.30/1.33) bütün Cl'leri 16°'nin Cd'sine kenetliyordu. CDv 0.034 → 0.013; regresyon testi var. Kanat sekmesi de aynı işlevi kullandığı için düzeldi
- [x] Gövde: Götten form çarpanı, ıslak alan, Munk momenti; girişim ve ek sürükleme; kritik kesitle CL max
- [x] İtki (Faz 5): QPROP biçimli pervane çözümü, UIUC ile kalibre iki pala ailesi; Drela motor modeli; ESC; batarya
- [x] Multirotor (Faz 6), performans (Faz 7), quadplane görevi (Faz 8), DXF/XYZ, yazdır/PDF, proje dosyası, geri al/yinele, ABD birimleri (Faz 9)
- [x] Taslak sürüm iş akışı ve tanıtım sayfası (`docs/`) (Faz 10)

Kararlar (araştırma özetleri): pervane ölçüm tabloları gömülmez, yalnız onlara uydurulmuş sabitler; Peukert yok; enerji katsayısı 0.92 beş ölçülmüş uçuştan; ESC kısmi gaz kaybı 0.37·(1−d)², T-Motor MN3508 tezgâh tablosundan; 3B panel yöntemi ertelendi.

- [x] Akış ve ısı görünümü: profil çevresinde hız/basınç/sıcaklık alanı (panel çözümü; içeride hız 0, yüzeyde |V| = |γ| ile denetlendi), yüzey ısı taşınım katsayısı (düz levha ve durma noktası bağıntılarıyla %1–3), 3B akış çizgileri, kuyruk dihedrali (V-kuyruk)
- [x] Bağımsız denetim (3 inceleme): 30'dan çok hata bulunup düzeltildi; ayrıntılar testlerde. Önemlileri: yatay kuyruk dikey kuyruğun ortasından geçince kararlılık ağa göre zıplıyordu; kanat iz düzlemindeki kuyruk; bozuk girdi uygulamayı kapatıyordu; ESC direnci gerilimi düşürmüyordu; hız zarfı arka tarafta kesiliyordu; eksi işaretli sayı girişi kayboluyordu

- [x] Hata payı çalışması (2027-01-01):
  - Pervane: UIUC Vol. 1–2'nin 149 pervanesine ayrı kesit sabitleri, 18 aile; ara boyutlarda uzaklık ağırlıklı ara değer. Ölçülmüş boyutta %1–4, görülmemiş boyutta ortalama itki %6, güç %8
  - Cl max: G–β sabiti 0.75 → 0.90 (kalibre mod). TR 824'te ortalama sapma %18 → %8; UIUC düşük Re'de tutunma kaybı ±%5
  - Kanat ilk kez rüzgâr tüneliyle karşılaştırıldı (TN 1270)
  - Polar tablosu: takılan açıda erken vazgeçip son noktayı Cl max sayma hatası düzeldi; S1223 (Re 5e5) çözülüyor; açı aralığı −12°'ye dek; eksik Re için uyarı
  - Görev her fazı kendi yüksekliğindeki havayla çözer; uç Mach sürüklemesi; ısı ortalaması yay uzunluğuyla; uyarılarda °F
- [x] 0.9.1: her sayfada yardım (`?`, F1), hata kutusu ve "Alanı göster", yeni giriş ekranı ve üç örnek, Linux paketleri (.deb, .rpm; CI pencereyi açıp boş olmadığını denetler), İngilizce ve Türkçe README, sürüm iş akışı

Açık:
- Taşıma eğimi ölçülenden %2–8 fazla (XFOIL sınıfı yöntemlerin bilinen sapması); kalın köklü kanatta CL max %19'a dek fazla; ince profilde (NACA 0009) Cl max %25 fazla
- E423, S1223, FX 63-137 Re < 10⁵'te yakınsamıyor; bir üst Re kullanılıp uyarı verilir. GOE 417a çoğu Re'de çözülemiyor
- Pervane: ileri uçuşta durağan kalibrasyon her zaman iyileştirmez; 19 inçten büyük pervane ölçümü yok
- Dikey tırmanışta gövde sürüklemesi yok; pervane arama, girilmiş ölçüm tablosunu kullanmaz
- Akış alanı viskoz değildir; su damlacığı ve buz modellenmez
- Multirotor gücü −%19…+%17: kalan fark bilinmeyen motor sabitleri, aviyonik tüketimi ve pervane markası; motor + pervane test düzeneği ölçümü gerekli
- DXF ezdxf denetiminden geçti, SolidWorks'te açılarak denenmedi; flaplı profilde menteşe köşesi spline'da yuvarlanır (1000 mm veterde 20° flap için ≈ 0,6 mm)
- Ters profil tasarımı, 3B panel yöntemi, tilt-rotor
- Depo sahibinde: GitHub Pages'i açma, deponun adını GR-343 yapma, kod imzalama sertifikası, güncelleyici imza anahtarı

</details>
